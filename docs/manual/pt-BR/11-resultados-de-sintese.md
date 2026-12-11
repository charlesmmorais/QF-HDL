# 11. Resultados de síntese e rótulos de qualidade

[Índice](README.md) · Anterior: [Implantações e Contratos de Síntese](10-implantacoes-e-contratos.md) · Próximo: [Verificador independente](12-verificador.md)

`qf build` sintetiza uma implantação: procura planos físicos para o módulo na malha, escolhe um segundo o contrato, verifica-o de novo com o verificador independente e registra a evidência. Este capítulo descreve a busca, o que ela responde e como ler a resposta. Não há sintaxe nova: tudo decorre do `deploy` do [capítulo 10](10-implantacoes-e-contratos.md).

## Semântica

### Etapas

1. **Elaboração.** O módulo é elaborado e o contrato é validado (E4003, E4004, E1014, E4005).
2. **Inviabilidade comprovada.** Antes de qualquer busca, o compilador procura provas de que nenhum plano satisfaz o contrato: o módulo tem mais qubits do que a malha tem sítios (E2001), ou um `require` contradiz um limite inferior válido para todo plano (E4001).
3. **Enumeração.** Cada candidato é um posicionamento inicial combinado com uma política de roteamento.
4. **Avaliação.** Cada candidato é roteado, decomposto em operações nativas, simplificado localmente e escalonado; suas métricas são medidas e cada `require` é avaliado. O estado do candidato é `accepted` (todos verdadeiros), `inconclusive` (algum desconhecido, nenhum falso) ou `rejected` (algum falso).
5. **Ordenação.** Os candidatos são ordenados pelo estado (`accepted` antes de `inconclusive`, antes de `rejected`) e depois pelos objetivos, como descrito no [capítulo 10](10-implantacoes-e-contratos.md). O primeiro é o plano escolhido.
6. **Verificação.** Só o plano escolhido é verificado de novo ([capítulo 12](12-verificador.md)); os demais candidatos são avaliados, não verificados.
7. **Evidência.** O resultado é registrado num arquivo QFC ([capítulo 13](13-evidencia-qfc.md)).

### Posicionamentos e políticas

Os qubits com `place` têm sítio fixo. Os demais são distribuídos pelos sítios livres: se há no máximo 5 040 arranjos, todos são enumerados e a exploração é **exaustiva**; caso contrário, o compilador gera posicionamentos heurísticos, um por sítio de partida, guiados pelo grafo de interações do módulo, e a exploração é declarada **não exaustiva**.

Cada posicionamento é combinado com cada política de roteamento:

| Política | Interação entre sítios não vizinhos |
|---|---|
| `swap` | Cadeia de SWAPs até a vizinhança; o mapa final fica livre. |
| `swap-restored` | Cadeia de SWAPs de ida e de volta; o mapa é restaurado. |
| `bridge` | Ponte de CX pelo caminho, com 4(d − 1) CX; todos os sítios são restaurados. |
| `clean-transfer` | Transferência da identidade para sítios comprovadamente em \|0⟩, com 2 CX por passo; SWAP se necessário. |

Numa malha com acopladores comutáveis, cada política aparece também com o sufixo `+couplers`, que permite ligar um acoplador e interagir diretamente. Na saída, cada interação aparece com a estratégia usada: `direct`, `coupler`, `swap`, `swap_restored`, `bridge`, `clean_transfer` ou `relabel` (um SWAP lógico realizado só pela troca de rótulos, sem portas).

A transferência limpa depende de os sítios não usados começarem em |0⟩ e descorrelacionados; essa premissa é registrada no plano. O motor não sintetiza movimentação física nem teleportação.

### Rótulos de qualidade

O resultado tem exatamente um rótulo de qualidade:

| Rótulo | Texto | Significado |
|---|---|---|
| `optimal` | `optimal (m = v; escopo)` | O primeiro objetivo atinge um limite inferior comprovado. Vale para essa métrica e nesse escopo, não globalmente. |
| `best_found` | `best found, not proven optimal` | O melhor plano encontrado, com a indicação de exploração exaustiva ou não. Não é prova de otimalidade. |
| `inconclusive` | `inconclusive` | O plano escolhido tem restrições não decididas (W4002). Não é aceito como plano verificado para o contrato. |
| `proven_infeasible` | `proven infeasible` | Há prova de que nenhum plano satisfaz o contrato (E4001 ou E2001). Lista as razões. |
| `no_plan_found` | `no plan found (not a proof)` | Nenhum candidato explorado satisfaz as restrições (E4006). Não é prova de inviabilidade. |

**Limites inferiores.** `optimal` só é atribuído quando o primeiro objetivo é uma métrica com limite inferior comprovado e o plano o atinge:

| Métrica | Limite inferior | Escopo |
|---|---|---|
| `qubits` | número de qubits do módulo | Nenhum plano usa menos sítios do que o módulo tem qubits. |
| `two_qubit_gates` | número de `cx` e `cz` lógicos | Síntese porta a porta: cada CX/CZ lógico precisa de ao menos uma porta nativa de dois qubits. |
| `swaps` | 0 | — |

Os mesmos limites, e `gates` ≥ 0, servem para provar E4001: o compilador analisa conjunções de átomos `m <= c`, `m < c` e `m == c`. Ele não deriva limites inferiores de `latency`, `depth` ou `risk`; um contrato impossível nessas métricas resulta em E4006, não em E4001.

**Conjunto de Pareto.** Entre os candidatos não rejeitados, os não dominados nos eixos `two_qubit_gates`, `latency`, `depth`, `qubits`, `risk` e `preserve_layout`, até 32, sem métricas repetidas. Nenhum deles é melhor que outro em todos os eixos: a ordem dos objetivos decide.

### Saída em texto

| Linha | Conteúdo |
|---|---|
| cabeçalho | `Módulo@Malha`, o rótulo de qualidade e sua justificativa. |
| `policy` | A política do plano escolhido. |
| `placement` | O sítio inicial de cada qubit lógico. |
| `metrics` | As métricas conhecidas; as desconhecidas são omitidas. Reconfigurações aparecem quando há alguma. |
| `strategies` | A estratégia de cada interação de dois qubits, com a linha da fonte. |
| `require` | Cada restrição: ✔ verdadeira, ✘ falsa, `?` desconhecida. |
| `explored` | Candidatos, posicionamentos, políticas, se a exploração foi exaustiva e o tamanho do conjunto de Pareto. |
| `verifier` | O veredito do verificador e o número de verificações ([capítulo 12](12-verificador.md)). |
| `wrote` | O arquivo QFC escrito e o início de seu hash ([capítulo 13](13-evidencia-qfc.md)). |

`qf build` encerra com o código 0 somente se o veredito do verificador for `verified`; caso contrário, com o código 1. Com `--json`, a resposta segue o esquema `qf.build.v1`: `deploy`, `synthesis` (esquema `qf.synthesis.v1`, com `plan`, `alternatives`, `pareto`, `exploration`, `lower_bounds`, `quality` e `objectives`), `warnings`, `verification`, `qfc` e, se um arquivo foi escrito, `written`. Nos objetos JSON, uma métrica desconhecida é `null`.

## Regras e limites

- Até 5 040 posicionamentos por política são enumerados exaustivamente.
- O conjunto de Pareto relatado tem no máximo 32 candidatos.
- Só o plano escolhido é verificado.
- A ordem é total e determinística: a mesma fonte, com a mesma versão da ferramenta, produz o mesmo plano.

## Diagnósticos

| Código | Quando |
|---|---|
| [E2001](17-diagnosticos.md#e2001--interaction-without-viable-realization) | Mais qubits do que sítios, ou nenhum candidato realizável. Rótulo `proven_infeasible`. |
| [E4001](17-diagnosticos.md#e4001--hard-constraint-violated) | Um `require` contradiz um limite inferior. Rótulo `proven_infeasible`. |
| [W4002](17-diagnosticos.md#w4002--hard-constraint-not-verifiable) | Restrição desconhecida no plano escolhido. Rótulo `inconclusive`. |
| [E4006](17-diagnosticos.md#e4006--no-plan-found) | O melhor candidato ainda viola alguma restrição. Rótulo `no_plan_found`. |

## Exemplo

Com os qubits em sítios vizinhos e `two_qubit_gates` como primeiro objetivo, o plano atinge o limite inferior:

<!-- file: optimal.qfhdl -->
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
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
}

deploy Bell on Line {
    place ctrl at 0;
    place target at 1;
    prefer minimize two_qubit_gates;
}
```

```console
$ qf build optimal.qfhdl --no-qfc
Bell@Line  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap
  placement   a→0  b→1
  metrics     qubits 2 · two-qubit gates 1 · depth 3 · latency 950 ns
  strategies
    line 6   direct          sites 0 and 1 are adjacent
  explored    4 candidates (1 placement × 4 policies), exhaustive; Pareto set 1
  verifier    verified (13 independent checks)
```

Pedir menos sítios do que o módulo tem qubits é comprovadamente impossível:

<!-- file: too-few-qubits.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a, b;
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
    native { h, cx, measure };
}

deploy Bell on Line {
    require qubits <= 1;
}
```

```console fails
$ qf build too-few-qubits.qfhdl --no-qfc
error[E4001]: `require qubits <= 1` cannot be satisfied
  --> too-few-qubits.qfhdl:21:5
   |
21 |     require qubits <= 1;
   |     ^^^^^^^^^^^^^^^^^^^^ provably violated
   = note: every plan has `qubits` ≥ 2, so `qubits <= 1` cannot hold
   = rule: §7.2 hard constraints

Bell@Line  proven infeasible — ["every plan has `qubits` ≥ 2, so `qubits <= 1` cannot hold"]
  no plan
```

Pedir uma latência menor que a de uma medição também é impossível, mas o compilador não deriva limites inferiores de latência e responde `no plan found`, que não é prova:

<!-- file: too-fast.qfhdl -->
```qfhdl
qfhdl 0.1;

module Bell() -> bit[2] {
    qubit a, b;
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
    native { h, cx, measure };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
}

deploy Bell on Line {
    require latency <= 500ns;
}
```

```console fails
$ qf build too-fast.qfhdl --no-qfc
error[E4006]: no plan satisfies the hard constraints in the explored space
  --> too-fast.qfhdl:24:5
   |
24 |     require latency <= 500ns;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^ not met by the closest candidate
   = note: explored all 6 placements × 4 policies; the closest candidate violates `latency <= 500ns`
   = note: other strategies (movement, teleportation) are outside the current engine; this is not a proof of infeasibility
   = rule: §7.2 absence of a heuristic solution does not prove infeasibility

Bell@Line  no plan found (not a proof) — explored all 6 placements × 4 policies; the closest candidate violates `latency <= 500ns`
  no plan
```

Uma malha sem arestas não realiza `cx`:

<!-- file: unconnected.qfhdl -->
```qfhdl
qfhdl 0.1;

module Pair() -> bit[2] {
    qubit a, b;
    h a;
    cx a, b;
    let result = measure [a, b];
    discard a;
    discard b;
    return result;
}

fabric Split {
    sites 2;
    native { h, cx, measure };
}

deploy Pair on Split {}
```

```console fails
$ qf build unconnected.qfhdl --no-qfc
error[E2001]: sites 0 and 1 are not connected in `Split`
 --> unconnected.qfhdl:6:5
  |
6 |     cx a, b;
  |     ^^^^^^^^ no viable realization on `Split`
  = rule: §6.2 interaction without viable realization

Pair@Split  proven infeasible — ["sites 0 and 1 are not connected in `Split`"]
  no plan
```

## Veja também

- Tutorial, [Lição 8 — Contratos de síntese](../../tutorial/pt-BR/08-contratos.md) e [Lição 10 — Projeto de arquitetura](../../tutorial/pt-BR/10-arquitetura.md).
- [CLI](16-cli.md#qf-build) para as opções de `qf build`.

## Especificação

- Manuscrito, [§7.4 Adaptive Synthesis Engine e análise ciente de estado](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#74-adaptive-synthesis-engine-e-análise-ciente-de-estado).
- Manuscrito, [§12.4 Evidência de compilação](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#124-evidência-de-compilação): rótulos estáveis da revisão 4.
