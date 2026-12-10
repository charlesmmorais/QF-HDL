# Lição 2 — Emaranhamento

[Índice](README.md) · Anterior: [O primeiro qubit](01-primeiro-qubit.md) · Próxima: [Qubits não se copiam nem se perdem](03-propriedade-linear.md)

**Objetivo:** criar o par de Bell, o estado emaranhado mais simples, e ver suas correlações.

## O conceito

Dois qubits têm quatro estados de base: |00⟩, |01⟩, |10⟩ e |11⟩.
A porta `cx` (NOT controlado) inverte o segundo qubit, o **alvo**, quando o primeiro, o **controle**, vale 1.

Aplicando `h` ao primeiro qubit e depois `cx`, obtemos o **estado de Bell** (|00⟩ + |11⟩)/√2.
Cada qubit isolado parece uma moeda honesta, mas os dois resultados são sempre iguais.
Esse estado não pode ser escrito como "um estado para o primeiro qubit e outro para o segundo": dizemos que os qubits estão **emaranhados**.

## O programa

<!-- file: bell.qfhdl -->
```qfhdl
// Lição 2: um par de Bell. Os dois bits sempre concordam.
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
```

Novidades:

- `bit[2]` é um vetor de dois bits.
- `measure [a, b]` mede os dois qubits e produz um vetor: `result[0]` vem de `a` e `result[1]` vem de `b`.

## Executar

```console
$ qf circuit bell.qfhdl
h a;
cx a, b;
result[0] = measure a;
result[1] = measure b;
discard a;
discard b;
effects: UAMD
$ qf run bell.qfhdl
outcome result[0] result[1]  1024 shots, seed 85961500
  00      511  ████████████████████                      exact 0.500000
  11      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

Os resultados `01` e `10` não aparecem: a probabilidade exata deles é zero, e o simulador omite resultados impossíveis.
Na coluna `outcome`, os bits aparecem na ordem declarada: primeiro `result[0]`, depois `result[1]`.

> **Por que isso não é só correlação clássica?** Duas moedas combinadas para cair iguais também dariam 00 e 11.
> A diferença aparece quando se mede em outras bases: as correlações do par de Bell violam a desigualdade de Bell, coisa que nenhum modelo de moedas combinadas de antemão consegue fazer.
> A lição 6 usa exatamente essa propriedade para teleportar um estado.

## Exercício

Acrescente `x b;` logo depois de `cx a, b;`.
Que resultados você espera agora?

<!-- edit: bell.qfhdl | cx a, b; | cx a, b;\n    x b; -->

<details>
<summary>Resposta</summary>

O `x` inverte `b` depois do emaranhamento, então os dois bits passam a ser sempre **diferentes**: este é outro estado de Bell, (|01⟩ + |10⟩)/√2.

```console
$ qf run bell.qfhdl
outcome result[0] result[1]  1024 shots, seed 85961500
  01      511  ████████████████████                      exact 0.500000
  10      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

</details>

## Resumo

- `cx` inverte o alvo quando o controle vale 1.
- `h` seguido de `cx` cria um par de Bell: resultados aleatórios, mas sempre correlacionados.
- `measure [a, b]` produz um vetor de bits.
