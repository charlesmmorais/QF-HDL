# Lição 1 — O primeiro qubit

[Índice](README.md) · Anterior: [Preparação](00-preparacao.md) · Próxima: [Emaranhamento](02-emaranhamento.md)

**Objetivo:** escrever, executar e entender um programa de um qubit.

## O conceito

Um bit clássico vale 0 ou 1.
Um **qubit** tem um estado que pode ser uma combinação dos dois, escrita α|0⟩ + β|1⟩, em que α e β são números complexos com |α|² + |β|² = 1.
Ao **medir** o qubit, o resultado é 0 com probabilidade |α|² e 1 com probabilidade |β|², e o estado deixa de ser uma combinação.

A porta de Hadamard, `h`, leva |0⟩ ao estado (|0⟩ + |1⟩)/√2, uma **superposição** igual.
Medir esse estado é como lançar uma moeda honesta.

## O programa

<!-- file: coin.qfhdl -->
```qfhdl
// Lição 1: uma moeda quântica. H leva |0> a uma superposição igual.
qfhdl 0.1;

module Coin() -> bit {
    qubit q;
    h q;
    let result = measure q;
    discard q;
    return result;
}
```

Linha a linha:

- `qfhdl 0.1;` declara a versão da linguagem. Todo arquivo começa assim.
- `module Coin() -> bit` declara um módulo sem parâmetros que devolve um bit clássico.
- `qubit q;` aloca um qubit. Na QF-HDL, todo qubit novo começa em |0⟩.
- `h q;` aplica a porta de Hadamard.
- `let result = measure q;` mede o qubit e guarda o resultado num bit imutável.
- `discard q;` libera o qubit. A lição 3 explica por que isso é obrigatório.
- `return result;` devolve o bit.

## Executar

```console
$ qf run coin.qfhdl
outcome result  1024 shots, seed 85961500
  0      511  ████████████████████                      exact 0.500000
  1      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

`qf run` faz duas coisas diferentes, e vale a pena separá-las:

- **A distribuição exata** (`exact 0.500000`): o simulador calcula as probabilidades de cada resultado diretamente do estado quântico. Para este programa, ½ e ½.
- **A amostragem** (`511` e `513`): o simulador repete o programa 1024 vezes (*shots*) e conta os resultados, como faria um experimento. As contagens flutuam em torno de 512, como numa moeda de verdade.

A nota final avisa que a simulação é ideal: sem ruído e sem tempo físico.
As lições 7 a 10 acrescentam um modelo de hardware.

## Sementes e reprodutibilidade

A amostragem usa um gerador pseudoaleatório com uma **semente** (*seed*).
Com a mesma semente, o resultado é sempre o mesmo, o que permite reproduzir um experimento.
Mude o número de repetições e a semente:

```console
$ qf run coin.qfhdl --shots 10 --seed 3
outcome result  10 shots, seed 3
  0        7  ████████████████████████████              exact 0.500000
  1        3  ████████████                              exact 0.500000
note: ideal model: no noise, no timing
```

Com apenas 10 repetições, 7 contra 3 é perfeitamente normal para uma moeda honesta.
Por isso a probabilidade exata e as contagens aparecem lado a lado: nunca julgue um programa quântico por um punhado de amostras.

## O circuito

`qf circuit` mostra o circuito lógico que o compilador extraiu do módulo:

```console
$ qf circuit coin.qfhdl
h q;
result = measure q;
discard q;
effects: UAMD
```

A última linha lista os **efeitos** do módulo, uma letra para cada tipo de operação que ele realiza: `U` evolução unitária (portas), `A` alocação, `M` medição e `D` descarte.
Os efeitos são verificados pelo compilador; por exemplo, um bloco `unitary` não pode medir (lição 5).

## Exercício

Troque `h q;` por `x q;` no arquivo `coin.qfhdl`.
A porta `x` é o NOT quântico: leva |0⟩ a |1⟩.
Qual distribuição você espera?

<!-- edit: coin.qfhdl | h q; | x q; -->

<details>
<summary>Resposta</summary>

O resultado passa a ser sempre 1: o estado |1⟩ não é uma superposição.

```console
$ qf run coin.qfhdl
outcome result  1024 shots, seed 85961500
  1     1024  ████████████████████████████████████████  exact 1.000000
note: ideal model: no noise, no timing
```

</details>

## Resumo

- Todo qubit começa em |0⟩; `h` cria uma superposição igual; `measure` produz um bit.
- `qf run` mostra a distribuição exata e uma amostragem reprodutível (`--shots`, `--seed`).
- `qf circuit` mostra o circuito lógico e os efeitos.
