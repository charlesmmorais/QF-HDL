# 12. Verificador independente e vereditos

[Índice](README.md) · Anterior: [Resultados de síntese](11-resultados-de-sintese.md) · Próximo: [Evidência QFC](13-evidencia-qfc.md)

Um plano do sintetizador é apenas um candidato. O verificador independente o confere de novo a partir do plano físico, da malha e do contrato, sem reutilizar o código de roteamento, decomposição, escalonamento ou métricas do compilador, e emite um veredito. Só um plano com veredito `verified` é um plano verificado.

## Semântica

### Verificações

Cada verificação termina em `pass`, `fail` ou `undecided`. Na ordem em que aparecem no relatório:

| Verificação | O que confere |
|---|---|
| `site maps` | Os mapas inicial e final são injetivos e estão dentro da malha. |
| `native operations` | Toda operação é nativa da malha. |
| `connectivity` | Toda operação de dois qubits age sobre uma aresta ativa naquele ponto; só acopladores declarados são reconfigurados. |
| `placement` | Toda diretiva `place` é respeitada. |
| `register shape` | O registro físico e os bits correspondem ao módulo. |
| `gate counts` | `two_qubit_gates`, `gates` e o número de reconfigurações, recontados. |
| `layout claim` | `preserve_layout`, recalculada a partir dos mapas. |
| `timing` | O caminho crítico, recalculado com as durações da malha (`latency`). |
| `schedule` | O escalonamento não sobrepõe operações num sítio, e as durações coincidem com as da malha. |
| `depth` | `depth`, recontada com durações unitárias. |
| `occupancy` | `qubits`, recontada. |
| `risk` | `risk`, recalculada; a soma pode diferir só pela ordem das parcelas (tolerância de 10⁻¹², absoluta abaixo de 1 e relativa acima). |
| `require …` | Uma verificação por restrição, avaliada somente sobre as métricas recalculadas. |
| `instrument equivalence` | O plano físico e o circuito lógico são o mesmo instrumento quântico. |

Toda métrica que um contrato pode citar é recalculada, exceto `swaps`, e comparada com o valor que o plano alega: uma divergência é `fail`. Uma métrica desconhecida nos dois lados (por exemplo, `risk` sem taxas de erro) não é divergência.

**`swaps` é desconhecida para o verificador.** Os SWAPs do roteamento não se distinguem dos SWAPs do programa e nem sempre sobrevivem à decomposição nativa e à simplificação. Por isso, `require swaps …` é sempre `undecided` na verificação, mesmo quando o compilador o considera verdadeiro.

**Equivalência.** Cada qubit de entrada do módulo é emaranhado maximamente com um qubit de referência (estado de Choi), e todos os ramos de medição são enumerados. Para cada resultado lógico, a probabilidade do ramo e o estado condicional das saídas e das referências devem coincidir, com tolerância absoluta de 10⁻⁹, em ponto flutuante de dupla precisão (FP64). Comparar estados, e não apenas distribuições, preserva as correlações com sistemas externos. É uma verificação numérica sob operações ideais, dentro de limites de recursos; não é prova simbólica. Os sítios que não recebem um qubit começam em |0⟩, como na síntese.

### Vereditos

| Veredito | Quando |
|---|---|
| `verified` | Todas as verificações passam e todo `require` é verdadeiro. |
| `failed` | Alguma verificação falha: o plano é refutado. |
| `inconclusive` | Nenhuma falha, mas alguma verificação não foi decidida, ou o candidato do sintetizador já era inconclusivo. |

O veredito é separado do rótulo de qualidade do [capítulo 11](11-resultados-de-sintese.md): a qualidade diz quão bom é o plano entre os explorados; o veredito diz se ele foi conferido.

**Consequências.**

| | `verified` | `inconclusive` | `failed` |
|---|---|---|---|
| Código de saída de `qf build` | 0 | 1 | 1 |
| Arquivo QFC | escrito | escrito, com o veredito | não escrito |
| Exportação física ([capítulo 14](14-openqasm.md#exportação-física)) | comentário "verified" | marcada NOT VERIFIED, com entrada `loss`; recusada com `--require-verified` | recusada |

Na saída em texto de `qf build`, a linha `verifier` traz o veredito e o número de verificações, seguida de cada verificação que não passou. No JSON, o objeto `verification` (esquema `qf.verify.v1`) traz `verdict`, `checks` (nome, estado e detalhe), `recomputed` (as métricas recalculadas: `qubits`, `two_qubit_gates`, `gates`, `configures`, `depth`, `latency`, `risk`, `preserve_layout`), `requirements`, `assumptions` e `method`.

## Regras e limites

- A verificação de equivalência simula um registro com todos os sítios do plano (ou todos os qubits lógicos, o que for maior) mais uma referência por qubit de entrada. Acima de 20 qubits nesse registro, ou de 4 096 ramos de medição, ela é `undecided` e o veredito é `inconclusive`, nunca `verified`.
- Só o plano escolhido é verificado; as alternativas e o conjunto de Pareto não são.
- O modelo é ideal: o verificador não estima fidelidade nem considera ruído.

## Diagnósticos

O verificador não emite diagnósticos do catálogo; seu resultado é o relatório. Restrições não decididas já na síntese produzem [W4002](17-diagnosticos.md#w4002--hard-constraint-not-verifiable).

## Exemplo

A implantação do [capítulo 10](10-implantacoes-e-contratos.md), com `require swaps <= 1`. O sintetizador sabe que o plano não usa SWAPs, mas o verificador não consegue recontá-los:

<!-- file: swaps.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a @port(ctrl), b @port(target);
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Line {
    sites 3;
    connect 0 <-> 1;
    connect 1 <-> 2;
    native { h, x, z, cx, swap, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration swap = 300ns;
    duration measure = 800ns;
    error h = 0.001;
    error cx = 0.01;
    error measure = 0.02;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 2;
    require qubits <= 3;
    require swaps <= 1;
    prefer minimize latency;
}
```

```console fails
$ qf build swaps.qfhdl --no-qfc
Bell@Line  best found, not proven optimal — best of all 1 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→2
  metrics     qubits 3 · two-qubit gates 3 · depth 5 · latency 1.15 µs · risk 0.0716
  strategies
    line 6   clean_transfer  1 clean transfer(s) (2 CX)
  require     ✔ qubits <= 3   ✔ swaps <= 1
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 3
  verifier    inconclusive (15 independent checks)
    ✘ require swaps <= 1: `swaps` is unknown for this plan (routing SWAPs cannot be attributed from the physical plan alone)
```

A restrição aparece com ✔ na linha `require`, que mostra a avaliação do sintetizador, e, na lista de verificações que não passaram (marcadas com ✘), com a razão de não ter sido decidida; o veredito é `inconclusive` e o código de saída é 1.

## Veja também

- Tutorial, [Lição 8 — Contratos de síntese](../../tutorial/pt-BR/08-contratos.md).
- [Capítulo 13](13-evidencia-qfc.md): como o veredito é registrado.

## Especificação

- Manuscrito, [§7.4 Adaptive Synthesis Engine e análise ciente de estado](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#74-adaptive-synthesis-engine-e-análise-ciente-de-estado): revisões 5 e 7, limites e independência do verificador.
- Manuscrito, [§12.4 Evidência de compilação](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#124-evidência-de-compilação).
