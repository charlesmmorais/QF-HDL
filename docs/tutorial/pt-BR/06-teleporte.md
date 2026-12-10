# Lição 6 — Teleporte

[Índice](README.md) · Anterior: [Unitários, adjuntos e módulos genéricos](05-unitarios-e-genericos.md) · Próxima: [Malhas](07-malhas.md)

**Objetivo:** juntar tudo o que vimos — superposição, emaranhamento, medição e realimentação — no protocolo de teleporte.

## O conceito

O teleporte transfere o estado de um qubit para outro usando um par de Bell e dois bits clássicos.
Nenhum qubit viaja, e o estado não é copiado: o original é destruído pela medição, como exige a não clonagem.

1. `a` e `b` formam um par de Bell. Imagine `b` num laboratório distante.
2. O qubit de origem, `src`, interage com `a`, e os dois são medidos, gerando dois bits.
3. Os bits são enviados por um canal clássico. Conforme seus valores, aplica-se `x` e/ou `z` em `b`.
4. Agora `b` está exatamente no estado que `src` tinha no início.

## O programa

Para ter algo a teleportar, o programa prepara `src` no estado ry(0,7)|0⟩ = cos(0,35)|0⟩ + sin(0,35)|1⟩.

<!-- file: teleport.qfhdl -->
```qfhdl
// Lição 6: teleportar o estado ry(0.7)|0> de `src` para `b` e medir `b`.
qfhdl 0.1;

module Teleport() -> bit {
    qubit src, a, b;
    ry(0.7) src;
    h a;
    cx a, b;
    cx src, a;
    h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    let result = measure b;
    discard src;
    discard a;
    discard b;
    return result;
}
```

```console
$ qf run teleport.qfhdl
outcome result  1024 shots, seed 85961500
  0      922  ████████████████████████████████████      exact 0.882421
  1      102  ████                                      exact 0.117579
note: ideal model: no noise, no timing
```

Se o teleporte funcionou, medir `b` dá 1 com probabilidade sin²(0,35) ≈ 0,117579, exatamente o valor calculado pelo simulador.
O resultado é **exato**: o simulador enumerou os quatro ramos de (`mz`, `mx`) e somou as probabilidades.

## Exercício

O teste acima tem uma fraqueza: só mede `b` na base computacional (Z), que é cega à **fase**.
Vamos medir na base X, aplicando `h b;` antes da medição.

**Parte 1.** Acrescente `h b;` na linha anterior a `let result = measure b;`.

<!-- edit: teleport.qfhdl | let result = measure b; | h b;\n    let result = measure b; -->

<details>
<summary>Resposta da parte 1</summary>

Na base X, o estado ry(0,7)|0⟩ dá 0 com probabilidade (1 + sin 0,7)/2 ≈ 0,822109:

```console
$ qf run teleport.qfhdl
outcome result  1024 shots, seed 85961500
  0      860  ██████████████████████████████████        exact 0.822109
  1      164  ██████                                    exact 0.177891
note: ideal model: no noise, no timing
```

</details>

**Parte 2.** Agora apague a correção de fase, a linha `if mz == 1 { z b; }`.
Na base Z, essa correção não fazia diferença nenhuma (experimente!). E na base X?

<!-- edit: teleport.qfhdl |     if mz == 1 { z b; }\n |  -->

<details>
<summary>Resposta da parte 2</summary>

Sem a correção, metade dos ramos entrega o estado com a fase errada, e a mistura dos dois casos dá uma moeda honesta:

```console
$ qf run teleport.qfhdl
outcome result  1024 shots, seed 85961500
  0      511  ████████████████████                      exact 0.500000
  1      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

Moral: **um único teste de base não valida um protocolo quântico.**
É por isso que o manuscrito (§14.1) testa o teleporte com seis estados de referência (±X, ±Y, ±Z) e com uma entrada emaranhada.

</details>

## Resumo

- O teleporte usa um par de Bell, duas medições e realimentação clássica.
- A correção `z` repara a fase; ela é invisível na base Z, mas essencial.
- Validar um protocolo exige testar em mais de uma base.
