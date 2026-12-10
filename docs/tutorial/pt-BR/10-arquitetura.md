# Lição 10 — Projeto de arquitetura

[Índice](README.md) · Anterior: [Evidência e reprodutibilidade](09-evidencia.md)

**Objetivo:** comparar arquiteturas candidatas para um mesmo problema, entender por que algoritmo e hardware precisam ser projetados juntos e levar o resultado para outras ferramentas.

## O conceito

Projetar um computador quântico é escolher compromissos.
Mais acopladores facilitam o roteamento, mas costumam custar portas mais lentas ou mais ruidosas.
A QF-HDL permite pôr esses compromissos à prova antes de construir o hardware: as mesmas descrições de malha e os mesmos contratos servem para avaliar alternativas.

Esta lição compara **dois circuitos equivalentes** em **duas malhas** com o mesmo número de sítios.
É uma versão em miniatura da hipótese H3 do manuscrito (§14), o codesign de algoritmo e topologia.

## O programa

<!-- file: architecture.qfhdl -->
```qfhdl
// Lição 10: dois circuitos GHZ equivalentes e duas arquiteturas candidatas.
qfhdl 0.1;

// Leque: o primeiro qubit controla todos os outros.
module Fan<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}

// Corrente: cada qubit passa a correlação para o seguinte.
module Chain<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[i - 1], q[i]; }
    let result = measure q;
    discard q;
    return result;
}

// Uma linha: barata de construir, mas sítios distantes exigem roteamento.
fabric Line5 {
    sites 5;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    connect 3 <-> 4;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration x = 50ns;
    duration z = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration reset = 500ns;
    error h = 0.001;
    error x = 0.001;
    error z = 0.001;
    error cx = 0.01;
    error measure = 0.02;
    error reset = 0.01;
}

// Uma estrela: um sítio central ligado a todos os outros, ao preço de um CX mais lento.
fabric Star5 {
    sites 5;
    connect 0 <-> 1;
    connect 0 <-> 2;
    connect 0 <-> 3;
    connect 0 <-> 4;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration x = 50ns;
    duration z = 50ns;
    duration cx = 150ns;
    duration measure = 800ns;
    duration reset = 500ns;
    error h = 0.001;
    error x = 0.001;
    error z = 0.001;
    error cx = 0.015;
    error measure = 0.02;
    error reset = 0.01;
}

deploy Fan<5> on Line5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}

deploy Fan<5> on Star5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}

deploy Chain<5> on Line5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}

deploy Chain<5> on Star5 {
    require latency <= 3us;
    prefer minimize two_qubit_gates;
    prefer minimize latency;
}
```

Novidades:

- Um arquivo pode ter vários módulos, malhas e implantações. `--deploy Módulo@Malha` escolhe qual compilar.
- `error cx = 0.01` declara a probabilidade de erro de cada `cx`; com as demais linhas `error`, alimenta a métrica `risk`. Toda operação usada pelo plano precisa de uma taxa: se faltar alguma, `risk` fica desconhecida em vez de ser calculada com as outras, e um `require risk` não pode ser decidido. Os valores são ilustrativos.
- Nenhum `place`: o compilador escolhe livremente o posicionamento entre as 5! = 120 possibilidades.

## Os dois circuitos são equivalentes

Antes de comparar custos, confirme que os dois módulos fazem a mesma coisa:

```console
$ qf check architecture.qfhdl
ok: 0 error(s), 0 warning(s); 2 callable(s), 2 fabric(s), 4 deployment(s)
$ qf run architecture.qfhdl -m Fan --args 5
outcome result[0] result[1] result[2] result[3] result[4]  1024 shots, seed 85961500
  00000      511  ████████████████████                      exact 0.500000
  11111      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
$ qf run architecture.qfhdl -m Chain --args 5
outcome result[0] result[1] result[2] result[3] result[4]  1024 shots, seed 85961500
  00000      511  ████████████████████                      exact 0.500000
  11111      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

As distribuições exatas coincidem.
(Na verdade, os dois circuitos preparam o mesmo estado GHZ de 5 qubits, não apenas as mesmas estatísticas.)

## Quatro combinações

```console
$ qf build architecture.qfhdl --deploy Fan@Line5 --no-qfc
Fan@Line5  best found, not proven optimal — best of all 120 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      bridge
  placement   q[0]→2  q[1]→1  q[2]→0  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 6 · depth 5 · latency 1.2 µs · risk 0.1623
  strategies
    line 8   direct          sites 2 and 1 are adjacent
    line 8   bridge          4-CX bridge over 2 hops; sites [1] restored for any state
    line 8   direct          sites 2 and 3 are adjacent
    line 8   bridge          4-CX bridge over 2 hops; sites [3] restored for any state
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
$ qf build architecture.qfhdl --deploy Fan@Star5 --no-qfc
Fan@Star5  optimal (two_qubit_gates = 4; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap
  placement   q[0]→0  q[1]→1  q[2]→2  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 4 · depth 6 · latency 1.45 µs · risk 0.1625
  strategies
    line 8   direct          sites 0 and 1 are adjacent
    line 8   direct          sites 0 and 2 are adjacent
    line 8   direct          sites 0 and 3 are adjacent
    line 8   direct          sites 0 and 4 are adjacent
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
$ qf build architecture.qfhdl --deploy Chain@Line5 --no-qfc
Chain@Line5  optimal (two_qubit_gates = 4; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap
  placement   q[0]→0  q[1]→1  q[2]→2  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 4 · depth 6 · latency 1.25 µs · risk 0.1422
  strategies
    line 18  direct          sites 0 and 1 are adjacent
    line 18  direct          sites 1 and 2 are adjacent
    line 18  direct          sites 2 and 3 are adjacent
    line 18  direct          sites 3 and 4 are adjacent
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
$ qf build architecture.qfhdl --deploy Chain@Star5 --no-qfc
Chain@Star5  best found, not proven optimal — best of all 120 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      swap
  placement   q[0]→1  q[1]→0  q[2]→2  q[3]→3  q[4]→4
  metrics     qubits 5 · two-qubit gates 10 · depth 12 · latency 2.35 µs · risk 0.2532 · swaps 2
  strategies
    line 18  direct          sites 1 and 0 are adjacent
    line 18  direct          sites 0 and 2 are adjacent
    line 18  swap            1 SWAP(s); final layout free
    line 18  swap            1 SWAP(s); final layout free
  require     ✔ latency <= 3us
  explored    480 candidates (120 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (14 independent checks)
```

Resumindo:

| Circuito | Malha | Portas de 2 qubits | Latência | `risk` | Qualidade |
|---|---|---|---|---|---|
| Leque | Linha | 6 | 1,20 µs | 0,1623 | melhor encontrado |
| Leque | Estrela | 4 | 1,45 µs | 0,1625 | ótimo (no escopo) |
| Corrente | Linha | 4 | 1,25 µs | 0,1422 | ótimo (no escopo) |
| Corrente | Estrela | 10 | 2,35 µs | 0,2532 | melhor encontrado |

O que a tabela ensina:

- **Não há arquitetura melhor em abstrato.** O leque combina com a estrela (todos os `cx` partem do centro); a corrente combina com a linha (cada `cx` liga vizinhos). Trocando os pares, o custo dispara: a corrente na estrela precisa de 10 portas de dois qubits.
- **Menos portas não significa mais rápido.** O leque na linha usa 6 portas, mas termina antes do leque na estrela, que usa 4: as pontes trabalham em paralelo, e o `cx` da linha é mais rápido.
- **O risco resume os erros declarados.** `risk` é Σ −ln(1 − eᵢ) sobre todas as operações do plano, cada uma com seu erro declarado (manuscrito §7.2); a probabilidade de nenhuma falha, sob a hipótese de erros independentes, é e^(−risk). Para a corrente na linha, e^(−0,1422) ≈ 86,7%. É um indicador do modelo, não uma fidelidade medida.

## Levar o resultado para outras ferramentas

O plano escolhido pode ser exportado para OpenQASM 3 e importado de volta:

```console
$ qf export architecture.qfhdl --deploy Chain@Line5 -o chain.qasm
info: QF-HDL allocates qubits in |0⟩; OpenQASM 3 leaves the initial state to the implementation (`qf export --reset`, or `reset_allocated` in the API, makes it explicit)
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
$ qf import chain.qasm
qfhdl 0.1;
// Imported from OpenQASM 3.0 by qf-hdl 0.1.0.
module Chain() -> bit[5] {
    qubit q[5];
    h q[0];
    cx q[0], q[1];
    cx q[1], q[2];
    cx q[2], q[3];
    cx q[3], q[4];
    let c0 = measure q[0];
    let c1 = measure q[1];
    let c2 = measure q[2];
    let c3 = measure q[3];
    let c4 = measure q[4];
    discard q;
    return [c0, c1, c2, c3, c4];
}
```

O arquivo `chain.qasm` pode ser aberto por outras ferramentas que leem OpenQASM 3.
A exportação leva o veredito do verificador. Um plano refutado nunca é exportado. Um plano que o verificador não conseguiu decidir (por exemplo, um `require latency` numa malha sem durações) é exportado com a marca `NOT VERIFIED`. Com `--require-verified`, esse plano é recusado, e cada checagem indecidida é listada com o que a tornaria decidível.
A importação produz um módulo QF-HDL comum: a malha e o contrato não fazem parte do OpenQASM e não voltam.

## Exercício

Exija no máximo 4 portas de dois qubits para o leque na linha.
Acrescente `require two_qubit_gates <= 4;` logo depois de `deploy Fan<5> on Line5 {`.

<!-- edit: architecture.qfhdl | deploy Fan<5> on Line5 { | deploy Fan<5> on Line5 {\n    require two_qubit_gates <= 4; -->

<details>
<summary>Resposta</summary>

```console fails
$ qf build architecture.qfhdl --deploy Fan@Line5 --no-qfc
error[E4006]: no plan satisfies the hard constraints in the explored space
  --> architecture.qfhdl:69:5
   |
69 |     require two_qubit_gates <= 4;
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ not met by the closest candidate
   = note: explored all 120 placements × 4 policies; the closest candidate violates `two_qubit_gates <= 4`
   = note: other strategies (movement, teleportation) are outside the current engine; this is not a proof of infeasibility
   = rule: §7.2 absence of a heuristic solution does not prove infeasibility

Fan@Line5  no plan found (not a proof) — explored all 120 placements × 4 policies; the closest candidate violates `two_qubit_gates <= 4`
  no plan
```

Mas a corrente prepara o mesmo estado na mesma linha com 4 portas!
A contradição é só aparente: o compilador sintetiza **o circuito que você escreveu**, porta a porta, e não reescreve o algoritmo.
Trocar o leque pela corrente é uma decisão de projeto, que fica com você, e por isso a mensagem diz *not a proof*.

</details>

## Desafio final

Projete sua própria malha de 5 sítios, por exemplo um anel (a linha com `connect 4 <-> 0`) ou um T, com durações e erros à sua escolha.
Acrescente implantações dos dois circuitos e preencha uma nova linha da tabela.
Alguma malha vence a linha para os dois circuitos ao mesmo tempo? A que custo?

Não há resposta única: este é o tipo de pergunta que a QF-HDL foi feita para ajudar a responder, com evidência verificável.

## Para onde ir agora

- **QF Studio** ([`studio/`](../../../studio/README.md)): as mesmas análises, com visualização da malha, da linha do tempo, do circuito e do estado, e um modo Aprender com exercícios corrigidos.
- **Agentes de IA:** `qf mcp` expõe as mesmas ferramentas a assistentes compatíveis com o Model Context Protocol (manuscrito §13), com a mesma verificação.
- **A especificação:** o [manuscrito](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md) detalha a semântica (§6), a síntese (§7), as hipóteses de pesquisa (§14) e o roteiro (§15).
- **Contribuir:** veja [CONTRIBUTING.md](../../../CONTRIBUTING.md). Dúvidas sobre a especificação têm um formulário próprio de *issue*.

## Resumo

- Circuitos equivalentes podem ter custos muito diferentes na mesma malha: algoritmo e arquitetura se projetam juntos.
- Contratos e preferências tornam os compromissos explícitos; `risk` resume os erros declarados sob um modelo simples.
- `qf export` leva planos para OpenQASM 3, com relatório de perdas; `qf import` traz programas de volta.
- O compilador preserva o circuito que você escreveu: ele não troca o seu algoritmo por outro.
