# Lição 5 — Unitários, adjuntos e módulos genéricos

[Índice](README.md) · Anterior: [Medição e realimentação](04-medicao-e-realimentacao.md) · Próxima: [Teleporte](06-teleporte.md)

**Objetivo:** reutilizar código quântico com blocos `unitary`, desfazê-los com `adjoint` e escrever módulos que valem para qualquer número de qubits.

## Blocos unitários e adjuntos

Toda sequência de portas é reversível: aplicar as portas inversas, na ordem contrária, devolve o estado original.
Essa operação inversa se chama **adjunto**.

Um bloco `unitary` agrupa portas que só fazem evolução unitária: nada de medir, alocar ou descartar.
Por isso o compilador consegue gerar o adjunto automaticamente.

<!-- file: echo.qfhdl -->
```qfhdl
// Lição 5: um unitário seguido do seu adjunto é a identidade.
qfhdl 0.1;

unitary Prepare(inout qubit q) {
    h q;
    rz(pi/4) q;
}

module Echo() -> bit {
    qubit q;
    Prepare(q);
    adjoint Prepare(q);
    let result = measure q;
    discard q;
    return result;
}
```

- `inout qubit q` empresta o qubit ao bloco, que o devolve ao terminar. Quem chama continua dono.
- `rz(pi/4)` é uma rotação de fase de π/4 em torno do eixo Z.
- `adjoint Prepare(q)` aplica o inverso de `Prepare`.

```console
$ qf circuit echo.qfhdl
h q;
rz(0.785398) q;
rz(-0.785398) q;
h q;
result = measure q;
discard q;
effects: UAMD
$ qf run echo.qfhdl
outcome result  1024 shots, seed 85961500
  0     1024  ████████████████████████████████████████  exact 1.000000
note: ideal model: no noise, no timing
```

O circuito mostra o adjunto gerado: as portas invertidas, em ordem contrária (`rz(-π/4)` e depois `h`, que é o próprio inverso).
O efeito final é a identidade, e o qubit volta a |0⟩ com certeza.

## Módulos genéricos

O estado **GHZ** generaliza o par de Bell para N qubits: (|00…0⟩ + |11…1⟩)/√2.
Em vez de escrever um módulo para cada N, declaramos N como parâmetro:

<!-- file: ghz.qfhdl -->
```qfhdl
// Lição 5: um estado GHZ em N qubits; N é escolhido quando o módulo é usado.
qfhdl 0.1;

module GHZ<const N: uint>() -> bit[N] {
    qubit q[N];
    h q[0];
    for i in 1..N { cx q[0], q[i]; }
    let result = measure q;
    discard q;
    return result;
}
```

- `<const N: uint>` declara um parâmetro inteiro conhecido em tempo de compilação.
- `qubit q[N]` aloca um vetor de N qubits.
- `for i in 1..N` repete o corpo para i = 1, 2, …, N−1 (o limite superior fica de fora). O laço é expandido durante a compilação, por isso seus limites precisam ser constantes.

O valor de N é passado com `--args`:

```console
$ qf circuit ghz.qfhdl --args 3
h q[0];
cx q[0], q[1];
cx q[0], q[2];
result[0] = measure q[0];
result[1] = measure q[1];
result[2] = measure q[2];
discard q[0];
discard q[1];
discard q[2];
effects: UAMD
$ qf run ghz.qfhdl --args 4
outcome result[0] result[1] result[2] result[3]  1024 shots, seed 85961500
  0000      511  ████████████████████                      exact 0.500000
  1111      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

Sem o argumento, o compilador avisa o que falta:

```console fails
$ qf run ghz.qfhdl
error[E4005]: `GHZ` expects 1 generic argument(s), found 0
 --> ghz.qfhdl:4:8
  |
4 | module GHZ<const N: uint>() -> bit[N] {
  |        ^^^ declared here

the program has 1 error(s)
```

## Exercício

Em `echo.qfhdl`, apague a linha `adjoint Prepare(q);`.
O que muda na distribuição?

<!-- edit: echo.qfhdl |     adjoint Prepare(q);\n |  -->

<details>
<summary>Resposta</summary>

Sem o adjunto, o qubit fica em (|0⟩ + e^{iπ/4}|1⟩)/√2.
A fase não altera as probabilidades na base computacional, então o resultado volta a ser uma moeda honesta:

```console
$ qf run echo.qfhdl
outcome result  1024 shots, seed 85961500
  0      511  ████████████████████                      exact 0.500000
  1      513  ████████████████████                      exact 0.500000
note: ideal model: no noise, no timing
```

A fase não aparece nesta medição, mas não é irrelevante: a lição 6 mostra um caso em que ela decide o resultado.

</details>

## Resumo

- `unitary` agrupa portas reversíveis; `adjoint` aplica o inverso, gerado pelo compilador.
- `inout` empresta um qubit sem transferir a propriedade.
- Parâmetros genéricos (`<const N: uint>`) e laços `for` geram famílias de circuitos; `--args` escolhe os valores.
