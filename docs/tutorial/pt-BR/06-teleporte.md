# Lição 6 — Teleporte

[Índice](README.md) · Anterior: [Unitários, adjuntos e módulos genéricos](05-unitarios-e-genericos.md) · Próxima: [Malhas](07-malhas.md)

**Objetivo:** juntar tudo o que vimos — superposição, emaranhamento, medição e realimentação — no protocolo de teleporte e empacotá-lo num módulo que outros módulos chamam.

## O conceito

O teleporte transfere o estado de um qubit para outro usando um par de Bell e dois bits clássicos.
Nenhum qubit viaja, e o estado não é copiado: o original é destruído pela medição, como exige a não clonagem.

1. `a` e `b` formam um par de Bell. Imagine `b` num laboratório distante.
2. O qubit de origem, `src`, interage com `a`, e os dois são medidos, gerando dois bits.
3. Os bits são enviados por um canal clássico. Conforme seus valores, aplica-se `x` e/ou `z` em `b`.
4. Agora `b` está exatamente no estado que `src` tinha no início.

## O programa

O protocolo fica num módulo próprio, `Teleport`, que qualquer outro módulo pode chamar. A assinatura diz o que acontece com a propriedade:

- `in qubit src`: o chamador entrega o qubit de origem; o módulo o consome.
- `-> qubit`: o módulo devolve um qubit novo, o que agora guarda o estado.

Para ter algo a teleportar, `Main` prepara `msg` no estado ry(0,7)|0⟩ = cos(0,35)|0⟩ + sin(0,35)|1⟩, chama `Teleport` e vincula o resultado com `let far = Teleport(msg);`.

<!-- file: teleport.qfhdl -->
```qfhdl
// Lição 6: um módulo de teleporte reutilizável, chamado por `Main` com o estado ry(0.7)|0>.
qfhdl 0.1;

module Teleport(in qubit src) -> qubit {
    qubit a, b;
    h a;
    cx a, b;
    cx src, a;
    h src;
    let mz = measure src;
    let mx = measure a;
    if mx == 1 { x b; }
    if mz == 1 { z b; }
    discard src;
    discard a;
    return b;
}

module Main() -> bit {
    qubit msg;
    ry(0.7) msg;
    let far = Teleport(msg);
    let result = measure far;
    discard far;
    return result;
}
```

O arquivo declara dois módulos, então diga ao `qf run` qual executar:

```console
$ qf run teleport.qfhdl --module Main
outcome result  1024 shots, seed 85961500
  0      922  ████████████████████████████████████      exact 0.882421
  1      102  ████                                      exact 0.117579
note: ideal model: no noise, no timing
```

Se o teleporte funcionou, medir `far` dá 1 com probabilidade sin²(0,35) ≈ 0,117579, exatamente o valor calculado pelo simulador.
O resultado é **exato**: o simulador enumerou os quatro ramos de (`mz`, `mx`) e somou as probabilidades.
As chamadas são expandidas na elaboração, então `Main` executa o protocolo como se ele tivesse sido escrito no próprio corpo.

## Propriedade através da chamada

Agora `far` pertence a `Main`: como qualquer qubit, precisa ser encerrado com `discard` (ou repassado com `return`); do contrário, `qf check` acusa E1005, como na lição 3.
E `msg` deixou de existir: a chamada o consumiu. Acrescente `h msg;` logo depois da chamada:

<!-- edit: teleport.qfhdl | let far = Teleport(msg); | let far = Teleport(msg);\n    h msg; -->

```console fails
$ qf check teleport.qfhdl
error[E1001]: use of qubit `msg` after it was transferred with `in`
  --> teleport.qfhdl:23:7
   |
22 |     let far = Teleport(msg);
   |     ------------------------ transferred with `in` here
23 |     h msg;
   |       ^^^ used here
   = note: qubit references are linear: after discard, transfer or return the capability no longer exists
   = rule: §6.2 linear ownership

failed: 1 error(s), 0 warning(s); 2 callable(s), 0 fabric(s), 0 deployment(s)
```

O erro aponta a chamada que tomou a propriedade: depois de `Teleport(msg)`, o estado vive apenas em `far`.
Remova a linha `h msg;` antes do exercício.

<!-- edit: teleport.qfhdl |     h msg;\n |  -->

## Exercício

O teste acima tem uma fraqueza: só mede `far` na base computacional (Z), que é cega à **fase**.
Vamos medir na base X, aplicando `h far;` antes da medição.

**Parte 1.** Acrescente `h far;` na linha anterior a `let result = measure far;`.

<!-- edit: teleport.qfhdl | let result = measure far; | h far;\n    let result = measure far; -->

<details>
<summary>Resposta da parte 1</summary>

Na base X, o estado ry(0,7)|0⟩ dá 0 com probabilidade (1 + sin 0,7)/2 ≈ 0,822109:

```console
$ qf run teleport.qfhdl --module Main
outcome result  1024 shots, seed 85961500
  0      860  ██████████████████████████████████        exact 0.822109
  1      164  ██████                                    exact 0.177891
note: ideal model: no noise, no timing
```

</details>

**Parte 2.** Agora apague a correção de fase, a linha `if mz == 1 { z b; }` em `Teleport`.
Na base Z, essa correção não fazia diferença nenhuma (experimente!). E na base X?

<!-- edit: teleport.qfhdl |     if mz == 1 { z b; }\n |  -->

<details>
<summary>Resposta da parte 2</summary>

Sem a correção, metade dos ramos entrega o estado com a fase errada, e a mistura dos dois casos dá uma moeda honesta:

```console
$ qf run teleport.qfhdl --module Main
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
- Um módulo com resultado é chamado com `let`: o argumento `in` é consumido, e o chamador passa a ser dono do qubit devolvido.
- A correção `z` repara a fase; ela é invisível na base Z, mas essencial.
- Validar um protocolo exige testar em mais de uma base.
