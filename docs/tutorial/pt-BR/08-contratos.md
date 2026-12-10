# Lição 8 — Contratos de síntese

[Índice](README.md) · Anterior: [Malhas](07-malhas.md) · Próxima: [Evidência e reprodutibilidade](09-evidencia.md)

**Objetivo:** dizer ao compilador o que um plano **precisa** cumprir e o que ele **deve preferir**, e interpretar a resposta quando nenhum plano serve.

## O conceito

Uma implantação pode trazer um **contrato de síntese** (manuscrito §7):

- `require` declara **restrições obrigatórias**. Um plano que viola qualquer uma é rejeitado.
- `prefer` declara **objetivos ordenados**. O primeiro decide; o segundo só desempata entre planos iguais no primeiro, e assim por diante (ordem lexicográfica).

As métricas disponíveis incluem `qubits`, `two_qubit_gates`, `depth`, `latency` e `risk` (manuscrito §7.2).

## O programa

A malha deste programa tem uma novidade: um **acoplador comutável** entre as pontas da linha, desligado no início.
Ligá-lo leva 300 ns (`duration configure`), mas permite um `cx` direto entre os sítios 0 e 3.

<!-- file: contract.qfhdl -->
```qfhdl
// Lição 8: um contrato de síntese. Os qubits ficam presos às duas pontas de uma linha
// com um acoplador comutável de longo alcance, e o plano precisa terminar em até 2 µs.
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

fabric AdaptiveLine {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    switchable 0 <-> 3 initially off;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration configure = 300ns;
}

deploy Bell on AdaptiveLine {
    place ctrl at 0;
    place target at 3;
    require qubits <= 4;
    require latency <= 2us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
```

```console
$ qf build contract.qfhdl --no-qfc
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap+couplers
  placement   a→0  b→3
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 8   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (12 independent checks)
```

O compilador comparou 8 políticas, algumas com e outras sem reconfiguração, e escolheu ligar o acoplador.
Duas linhas merecem atenção:

- **`optimal`, com escopo.** Desta vez o rótulo é `optimal`, e a frase seguinte diz em que sentido: na síntese porta a porta, cada `cx` lógico precisa de pelo menos uma porta nativa de dois qubits, e o plano usa exatamente uma. A otimalidade vale para essa métrica e esse escopo, não para tudo.
- **`require`.** Cada restrição aparece com ✔ e foi conferida também pelo verificador independente. A latência de 1,25 µs soma `h` (50 ns), a reconfiguração (300 ns), o `cx` (100 ns) e a medição (800 ns).

## Quando nenhum plano serve

`contract-impossible.qfhdl` é o mesmo programa com `require latency <= 500ns;`.
Só a medição já leva 800 ns:

```console fails
$ qf build contract-impossible.qfhdl --no-qfc
error[E4006]: no plan satisfies the hard constraints in the explored space
  --> contract-impossible.qfhdl:32:5
   |
32 |     require latency <= 500ns;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^ not met by the closest candidate
   = note: explored all 1 placements × 8 policies; the closest candidate violates `latency <= 500ns`
   = note: other strategies (movement, teleportation) are outside the current engine; this is not a proof of infeasibility
   = rule: §7.2 absence of a heuristic solution does not prove infeasibility

Bell@AdaptiveLine  no plan found (not a proof) — explored all 1 placements × 8 policies; the closest candidate violates `latency <= 500ns`
  no plan
```

Leia a resposta com cuidado: o compilador **não** diz que o contrato é impossível.
Diz que nenhum plano no espaço explorado o cumpre, aponta a restrição violada pelo candidato mais próximo e lembra que outras estratégias (mover átomos, teleportar qubits) ficam fora do motor atual.

A QF-HDL distingue as duas situações com códigos diferentes (manuscrito §12.4):

| Código | Rótulo | Significado |
|---|---|---|
| E4001 | `proven_infeasible` | Há uma prova de que nenhum plano pode cumprir o contrato, por exemplo, pedir menos qubits do que o módulo usa. |
| E4006 | `no_plan_found` | Nenhum plano encontrado; isso **não** é prova de impossibilidade. |

Neste exemplo, *você* sabe que o contrato é impossível, porque a medição sozinha passa do limite.
O compilador ainda não deriva esse limite inferior de latência e, por isso, não afirma mais do que sabe.

## Exercício

Inverta a ordem das preferências em `contract.qfhdl`, colocando `prefer minimize latency;` antes de `prefer minimize two_qubit_gates;`.
O que o compilador escolhe agora?

<!-- edit: contract.qfhdl | prefer minimize two_qubit_gates;\n    prefer minimize latency; | prefer minimize latency;\n    prefer minimize two_qubit_gates; -->

<details>
<summary>Resposta</summary>

```console
$ qf build contract.qfhdl --no-qfc
Bell@AdaptiveLine  best found, not proven optimal — best of all 1 placements × 8 policies; optimality beyond these strategies is not claimed
  policy      clean-transfer
  placement   a→0  b→3
  metrics     qubits 3 · two-qubit gates 5 · depth 5 · latency 1.15 µs
  strategies
    line 8   clean_transfer  2 clean transfer(s) (4 CX)
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (12 independent checks)
```

O compilador agora prefere a latência: em vez de pagar 300 ns para ligar o acoplador, ele leva o estado de `b` até perto de `a` por **transferências limpas**.
Como os sítios do caminho estão em |0⟩, cada passo custa 2 `cx`, e não os 3 de um SWAP: é uma síntese **ciente do estado** (manuscrito §7.4).
O plano fica 100 ns mais rápido, mas usa 5 portas de dois qubits em vez de 1.

Os dois planos são o `Pareto set 2` da saída: nenhum domina o outro, e é a ordem das preferências que decide.
Não existe "o melhor plano" sem dizer melhor em quê.

</details>

## Resumo

- `require` rejeita planos; `prefer` ordena os aceitos, lexicograficamente.
- Malhas podem ter acopladores comutáveis; o compilador decide se vale a pena reconfigurá-las.
- `optimal` sempre vem com métrica e escopo; `no plan found` (E4006) não é prova de impossibilidade, ao contrário de E4001.
- Mudar a ordem das preferências muda o plano: compromissos são explícitos.
