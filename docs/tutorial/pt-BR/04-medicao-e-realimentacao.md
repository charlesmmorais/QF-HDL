# Lição 4 — Medição e realimentação

[Índice](README.md) · Anterior: [Qubits não se copiam nem se perdem](03-propriedade-linear.md) · Próxima: [Unitários, adjuntos e módulos genéricos](05-unitarios-e-genericos.md)

**Objetivo:** usar resultados de medição para decidir o que fazer em seguida, dentro do mesmo programa.

## O conceito

Num computador quântico real, a medição é feita durante a execução, e o controlador clássico pode reagir ao resultado antes de o programa terminar.
Isso se chama **realimentação clássica** (*feedback*) e é o ingrediente que falta para protocolos como o teleporte (lição 6) e a correção de erros.

Na QF-HDL, o resultado de uma medição é um valor clássico comum, que pode aparecer numa condição `if`.

## O programa

<!-- file: feedback.qfhdl -->
```qfhdl
// Lição 4: medir dois qubits e agir sobre o resultado clássico.
// `m` é lido como um inteiro little-endian: m == 2 significa m[1] = 1 e m[0] = 0.
qfhdl 0.1;

module Feedback() -> bit {
    qubit a, b, flag;
    h a;
    h b;
    let m = measure [a, b];
    if m == 2 { x flag; }
    let result = measure flag;
    discard a;
    discard b;
    discard flag;
    return result;
}
```

Dois qubits em superposição geram, ao serem medidos, quatro resultados equiprováveis.
O vetor `m` tem dois bits; numa comparação, ele é lido como um **inteiro sem sinal little-endian**: `m[0]` é o bit menos significativo (manuscrito §11, decisão (d)).
Assim, `m == 2` vale exatamente quando `m[1] = 1` e `m[0] = 0`.
Quando a condição vale, o programa inverte o qubit `flag`.

## Executar

```console
$ qf circuit feedback.qfhdl
h a;
h b;
m[0] = measure a;
m[1] = measure b;
if ([m[0], m[1]] == 2) {
    x flag;
}
result = measure flag;
discard a;
discard b;
discard flag;
effects: UAMDC
$ qf run feedback.qfhdl
outcome result  1024 shots, seed 85961500
  0      779  ██████████████████████████████            exact 0.750000
  1      245  ██████████                                exact 0.250000
note: ideal model: no noise, no timing
```

Um dos quatro resultados de `m` dispara o `x`, então `flag` vale 1 com probabilidade exata ¼.
O efeito `C` (controle clássico) apareceu na lista de efeitos.

O simulador calcula a distribuição exata **enumerando os ramos**: para cada resultado possível de cada medição, ele segue o programa e soma as probabilidades.
É assim que ele chega a 0,75 sem depender da amostragem.

## Exercício

Faça `flag` valer 1 quando os dois bits de `m` forem **diferentes**.
Dica: a condição aceita `||` (ou) e `&&` (e).

<!-- edit: feedback.qfhdl | if m == 2 { | if m == 1 || m == 2 { -->

<details>
<summary>Resposta</summary>

Os bits são diferentes quando `m` vale 1 (`m[0] = 1`, `m[1] = 0`) ou 2.
Troque a condição por `if m == 1 || m == 2 { x flag; }`:

```console
$ qf run feedback.qfhdl
outcome result  1024 shots, seed 85961500
  0      511  ████████████████████                      exact 0.500000
  1      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

Outra forma é testar os bits um a um: `if m[0] != m[1] { x flag; }`.

</details>

## Resumo

- Resultados de medição são valores clássicos e podem controlar portas com `if`.
- Um vetor de bits numa comparação é lido como inteiro little-endian: `m[0]` é o bit menos significativo.
- A distribuição exata de programas com realimentação é obtida por enumeração de ramos.
