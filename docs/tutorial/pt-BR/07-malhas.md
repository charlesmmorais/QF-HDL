# Lição 7 — Malhas: o hardware entra em cena

[Índice](README.md) · Anterior: [Teleporte](06-teleporte.md) · Próxima: [Contratos de síntese](08-contratos.md)

**Objetivo:** descrever um hardware com `fabric`, implantar um módulo nele com `deploy` e entender o que o compilador faz quando dois qubits que precisam interagir não são vizinhos.

## O conceito

Até aqui, qualquer par de qubits podia receber um `cx`.
Num chip real, isso não é verdade: os qubits ficam em **sítios**, e só alguns pares de sítios têm um **acoplador** que permite portas de dois qubits.

A QF-HDL separa três coisas (manuscrito §5.2 e §7.1):

- o **módulo**, que diz *o que* computar, sem falar de hardware;
- a **malha** (`fabric`), que descreve o hardware: sítios, acopladores, portas nativas e durações;
- a **implantação** (`deploy`), que liga um módulo a uma malha e diz como avaliar os planos possíveis.

O compilador transforma o circuito lógico num **plano físico** para a malha.
Esse processo se chama **síntese** e envolve escolher onde cada qubit fica (**posicionamento**) e como realizar interações entre sítios distantes (**roteamento**).

## O programa

<!-- file: line.qfhdl -->
```qfhdl
// Lição 7: um estado GHZ implantado numa linha de quatro sítios.
qfhdl 0.1;

module GHZ<const N: uint>() -> bit[N] {
    qubit q[N] @port(data);
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}

fabric Line4 {
    sites 4;
    connect 0 <-> 1;
    connect 1 <-> 2;
    connect 2 <-> 3;
    native { h, x, z, cx, measure, reset };
    duration h = 50ns;
    duration x = 50ns;
    duration z = 50ns;
    duration cx = 100ns;
    duration measure = 800ns;
    duration reset = 500ns;
}

deploy GHZ<4> on Line4 {
    place data[0] at 0;
    prefer minimize two_qubit_gates;
}
```

- `@port(data)` dá um **rótulo exportado** aos qubits, para que a implantação possa se referir a eles sem depender dos nomes internos do módulo.
- `sites 4` e as linhas `connect` descrevem uma linha: 0 — 1 — 2 — 3.
- `native` lista as portas que o hardware executa diretamente.
- As durações são **ilustrativas**: servem para o compilador estimar a latência, não são calibração de um chip real.
- `place data[0] at 0` fixa o primeiro qubit no sítio 0.
- `prefer minimize two_qubit_gates` pede ao compilador que prefira planos com menos portas de dois qubits, em geral as mais ruidosas.

O problema: `q[0]` precisa interagir com `q[1]`, `q[2]` e `q[3]`, mas na linha só é vizinho de um sítio.

## Compilar

`qf build` sintetiza o plano e o verifica:

```console
$ qf build line.qfhdl --no-qfc
GHZ@Line4  best found, not proven optimal — best of all 6 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      swap
  placement   q[0]→0  q[1]→1  q[2]→2  q[3]→3
  metrics     qubits 4 · two-qubit gates 5 · depth 7 · latency 1.35 µs · swaps 2
  strategies
    line 7   direct          sites 0 and 1 are adjacent
    line 7   swap            1 SWAP(s); final layout free
    line 7   swap            1 SWAP(s); final layout free
  explored    24 candidates (6 placements × 4 policies), exhaustive; Pareto set 2
  verifier    verified (13 independent checks)
```

(`--no-qfc` evita gravar o arquivo de evidência, assunto da lição 9.)

Linha a linha:

- **O rótulo de qualidade.** `best found, not proven optimal` diz que este é o melhor plano entre os que o compilador explorou, e **não** que é o melhor possível. O compilador nunca chama de ótimo o que não provou (manuscrito §12.4).
- **`policy` e `strategies`.** Para cada `cx`, o compilador mostra a estratégia usada e a linha do código-fonte de origem. A primeira interação é direta (sítios vizinhos); nas outras, um **SWAP** troca dois qubits de lugar para aproximá-los.
- **`placement`.** Com `q[0]` fixo no sítio 0, sobram 3! = 6 maneiras de posicionar os demais; para cada uma, 4 políticas de roteamento. A exploração de 24 candidatos é **exaustiva**.
- **`Pareto set 2`.** Dois candidatos são não dominados: nenhum é melhor que o outro em todas as métricas. A preferência declarada escolhe entre eles.
- **`verifier`.** Um verificador independente do sintetizador refaz 13 checagens sobre o plano (portas nativas, conectividade, posicionamento, tempos, recontagem de cada métrica que o contrato pode citar, equivalência com o circuito lógico e outras). Um plano só sai do compilador depois de passar por ele.

## O circuito físico

`qf export --physical` mostra o plano como um programa OpenQASM 3, a linguagem de troca mais comum entre ferramentas quânticas:

```console
$ qf export line.qfhdl --physical
OPENQASM 3.0;
include "stdgates.inc";
// Translation by qf-hdl 0.1.0 from `GHZ`.
// Physical plan verified by the independent verifier (qf-verify).
// q[0] = s0 (@port data[0])
// q[1] = s1 (@port data[1])
// q[2] = s2 (@port data[2])
// q[3] = s3 (@port data[3])
qubit[4] q;
bit[4] c; // c[0] = result[0], c[1] = result[1], c[2] = result[2], c[3] = result[3]
h q[0];
cx q[1], q[0];
cx q[0], q[1];
cx q[2], q[1];
cx q[1], q[2];
cx q[2], q[3];
c[0] = measure q[2];
c[1] = measure q[0];
c[2] = measure q[1];
c[3] = measure q[3];
// discard q[0]
// discard q[1]
// discard q[2]
// discard q[3]
info: QF-HDL allocates qubits in |0⟩; OpenQASM 3 leaves the initial state to the implementation (`qf export --reset`, or `reset_allocated` in the API, makes it explicit)
info: `discard` has no OpenQASM statement; the qubit is left idle and never read again
```

Aqui `q[i]` é o **sítio** i, não o qubit lógico.
Duas observações:

- **Por que só 5 portas de dois qubits?** Um SWAP custa 3 `cx`, então a conta ingênua dá 1 + 3 + 1 + 3 + 1 = 9. Mas cada SWAP começa com o mesmo `cx` que acabou de ser aplicado, e dois `cx` iguais seguidos se cancelam. O otimizador local do compilador remove esses pares, e restam 5.
- **O mapa final mudou.** Como os SWAPs moveram `q[0]` até o sítio 2, a medição de `result[0]` lê o sítio 2 (`c[0] = measure q[2]`). O compilador registra o mapa final; a frase `final layout free` na saída de `qf build` diz que a implantação permitia isso.

As duas linhas `info:` são o **relatório de perdas** da exportação: o que a QF-HDL garante e o OpenQASM 3 não expressa.
Nada é perdido em silêncio.

## O posicionamento importa

Agora fixe `q[0]` no sítio 1, no meio da linha (`line-center.qfhdl` é igual a `line.qfhdl`, exceto por `place data[0] at 1;`):

```console
$ qf build line-center.qfhdl --no-qfc
GHZ@Line4  best found, not proven optimal — best of all 6 placements × 4 policies; optimality beyond these strategies is not claimed
  policy      bridge
  placement   q[0]→1  q[1]→2  q[2]→3  q[3]→0
  metrics     qubits 4 · two-qubit gates 4 · depth 4 · latency 1.1 µs
  strategies
    line 7   direct          sites 1 and 2 are adjacent
    line 7   bridge          4-CX bridge over 2 hops; sites [2] restored for any state
    line 7   direct          sites 1 and 0 are adjacent
  explored    24 candidates (6 placements × 4 policies), exhaustive; Pareto set 1
  verifier    verified (13 independent checks)
```

No meio da linha, `q[0]` tem dois vizinhos, e o qubit restante é alcançado por uma **ponte** (*bridge*): quatro `cx` que realizam a interação à distância e devolvem o sítio intermediário ao estado original, sem mover ninguém.
Com o cancelamento de pares, o plano fica com 4 portas de dois qubits e 1,1 µs, melhor que o anterior nas duas métricas.

## Quanto custa, no mínimo?

As estratégias do compilador são heurísticas.
Para saber o custo mínimo **exato** de um `cx` de longa distância, use o oráculo, que faz uma busca exaustiva:

```console
$ qf oracle --qubits 4 --control 0 --target 3
min CX = 7 CX(q0 → q3) on a 4-qubit line, output permutation allowed
  sequence    cx 0,1; cx 1,0; cx 0,1; cx 1,2; cx 2,1; cx 1,2; cx 2,3
  permutation [1, 2, 0, 3]
  breadth-first search over GF(2) linear reversible maps (exact) (3779 states explored)
$ qf oracle --qubits 4 --control 0 --target 3 --restore
min CX = 8 CX(q0 → q3) on a 4-qubit line, layout restored
  sequence    cx 0,1; cx 1,2; cx 2,3; cx 1,2; cx 0,1; cx 1,2; cx 2,3; cx 1,2
  breadth-first search over GF(2) linear reversible maps (exact) (7668 states explored)
```

Para um `cx` entre as pontas de uma linha de 4 sítios, o mínimo é 7 se os qubits puderem terminar em outra ordem, e 8 se a ordem original tiver de ser restaurada.
Esses números são **provas**, não estimativas: a busca em largura percorre todas as transformações possíveis até achar a primeira que serve (manuscrito, Apêndice A.2).

## Exercício

Fixe `q[0]` no sítio 2 (edite `line.qfhdl`) e compile.
O resultado deve ser equivalente ao de `line-center.qfhdl`: por quê?

<details>
<summary>Resposta</summary>

A linha é simétrica: o sítio 2 tem dois vizinhos, como o sítio 1, e o qubit restante fica a dois passos, como antes.
Você deve obter outra ponte com 4 portas de dois qubits e 1,1 µs, espelhada.

</details>

## Resumo

- `fabric` descreve o hardware; `deploy` liga um módulo a uma malha; `place` fixa qubits em sítios usando rótulos `@port`.
- Interações distantes são roteadas por SWAP (move qubits) ou ponte (não move); o otimizador cancela portas redundantes.
- Toda saída traz um rótulo de qualidade honesto e passa por um verificador independente.
- `qf oracle` calcula o custo mínimo exato de um `cx` de longa distância numa linha.
