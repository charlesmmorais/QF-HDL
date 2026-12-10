# 5. Blocos unitários e `adjoint`

[Índice](README.md) · Anterior: [Módulos](04-modulos.md) · Próximo: [Portas](06-portas.md)

Um bloco `unitary` declara uma operação unitária reutilizável sobre qubits recebidos como parâmetros. Por ser unitária, admite a forma inversa `adjoint`, que o compilador deriva automaticamente.

## Sintaxe

```ebnf
unitary     = "unitary" , id , "(" , [ params ] , ")" , block ;
```

```ebnf
call        = [ "adjoint" ] , call_expr , ";" ;
```

## Semântica

**Corpo.** O corpo de um bloco `unitary` admite somente o efeito U (evolução unitária, [capítulo 8](08-propriedade-linear-e-efeitos.md#efeitos)): portas unitárias, chamadas a outros blocos `unitary` (inclusive `adjoint`), laços `for`, blocos `parallel`, vínculos `let` constantes e `if` com condição constante. Não admite alocação, medição, `discard`, `reset`, `if` sobre resultados de medição nem chamadas a módulos.

**Parâmetros.** Somente qubits e vetores de qubits, em modo `inout` (o padrão). Parâmetros clássicos ficam fora do núcleo: portas parametrizadas definidas pelo usuário ainda não existem. Um parâmetro `in` transferiria o qubit a um bloco que não pode liberá-lo; toda chamada a ele é, portanto, rejeitada. Blocos `unitary` não têm parâmetros genéricos nem resultado.

**Uso.** Um bloco `unitary` é chamado de dentro de um módulo ou de outro bloco unitário, como instrução: `Prepare(q);`. Não é ponto de entrada: `qf circuit` e `qf run` elaboram apenas módulos.

**Adjunto.** `adjoint U(args);` aplica U†. O compilador expande o corpo de U e emite as portas em ordem inversa, cada uma substituída por sua adjunta:

| Porta | Adjunta |
|---|---|
| `h`, `x`, `y`, `z`, `cx`, `cz`, `swap` | a própria porta |
| `s` | `sdg` (S†) |
| `t` | `tdg` (T†) |
| `rx(θ)`, `ry(θ)`, `rz(θ)` | a mesma rotação com `-θ` |

`sdg` e `tdg` aparecem nos circuitos elaborados e nas exportações, mas não são escritas na fonte: obtêm-se com `adjoint`. `adjoint` aplicado a um módulo é rejeitado, porque medição, `reset`, perda e descarte não são invertíveis em geral.

## Regras e limites

- Recursão entre blocos unitários é rejeitada, como entre módulos.
- `adjoint` só aparece em chamadas usadas como instrução, nunca em `let`.
- Um bloco `unitary` é verificado isoladamente, mesmo que nunca seja chamado.

## Diagnósticos

| Código | Quando |
|---|---|
| [E1003](17-diagnosticos.md#e1003--adjoint-of-a-non-unitary-operation) | `adjoint` aplicado a um módulo. |
| [E1005](17-diagnosticos.md#e1005--qubit-never-released) | Chamada a um bloco com parâmetro `in`. |
| [E1007](17-diagnosticos.md#e1007--recursive-call) | Chamada recursiva. |
| [E1018](17-diagnosticos.md#e1018--classical-parameter-outside-the-core) | Parâmetro `bit`, `uint` ou `bool` num bloco `unitary`. |
| [E1019](17-diagnosticos.md#e1019--effect-not-allowed-in-unitary) | Alocação, medição, `discard`, `reset`, controle clássico ou chamada a módulo dentro de `unitary`. |

## Exemplo

O adjunto desfaz a preparação; a saída ideal é sempre `00`:

<!-- file: echo.qfhdl -->
```qfhdl
qfhdl 0.1;

unitary Prepare(qubit[2] q) {
    h q[0];
    s q[0];
    rx(pi / 3) q[1];
    t q[1];
    cx q[0], q[1];
}

module Echo() -> bit[2] {
    qubit q[2];
    Prepare(q);
    adjoint Prepare(q);
    let m = measure q;
    discard q;
    return m;
}
```

```console
$ qf circuit echo.qfhdl
h q[0];
s q[0];
rx(1.047198) q[1];
t q[1];
cx q[0], q[1];
cx q[0], q[1];
tdg q[1];
rx(-1.047198) q[1];
sdg q[0];
h q[0];
m[0] = measure q[0];
m[1] = measure q[1];
discard q[0];
discard q[1];
effects: UAMD
$ qf run echo.qfhdl --shots 100
outcome m[0] m[1]  100 shots, seed 85961500
  00      100  ████████████████████████████████████████  exact 1.000000
note: ideal model: no noise, no timing
```

Efeitos proibidos e `adjoint` de um módulo:

<!-- file: not-unitary.qfhdl -->
```qfhdl
qfhdl 0.1;

unitary Bad(qubit q, bit b) {
    reset q;
    let m = measure q;
}

module Coin() -> bit {
    qubit q;
    h q;
    let m = measure q;
    discard q;
    return m;
}

module Main() {
    adjoint Coin();
}
```

```console fails
$ qf check not-unitary.qfhdl
error[E1018]: classical parameters of `unitary` blocks are not part of the core
 --> not-unitary.qfhdl:3:22
  |
3 | unitary Bad(qubit q, bit b) {
  |                      ^^^^^ user-defined parameterized gates are outside the initial core
  = rule: §11

error[E1019]: reset is not allowed in `unitary Bad`
 --> not-unitary.qfhdl:4:5
  |
3 | unitary Bad(qubit q, bit b) {
  |         --- declared `unitary` here
4 |     reset q;
  |     ^^^^^^^^ effect D (discard_or_reset)
  = note: a `unitary` block admits only effect U
  = rule: §6.2 effects

error[E1019]: measurement is not allowed in `unitary Bad`
 --> not-unitary.qfhdl:5:5
  |
3 | unitary Bad(qubit q, bit b) {
  |         --- declared `unitary` here
5 |     let m = measure q;
  |     ^^^^^^^^^^^^^^^^^^ effect M (measure)
  = note: a `unitary` block admits only effect U
  = rule: §6.2 effects

error[E1003]: `adjoint` requires a `unitary`, but `Coin` is a `module`
  --> not-unitary.qfhdl:17:13
   |
 8 | module Coin() -> bit {
   |        ---- declared as `module` here
17 |     adjoint Coin();
   |             ^^^^ not unitary
   = note: measurement, reset, loss and discard are not invertible in general
   = rule: §5.4, §6.2

failed: 4 error(s), 0 warning(s); 3 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- [Portas](06-portas.md) para as matrizes das portas e de suas adjuntas.
- Tutorial, [Lição 5 — Unitários e genéricos](../../tutorial/pt-BR/05-unitarios-e-genericos.md).

## Especificação

- Manuscrito, [§5.4 Hierarquia e reversibilidade](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#54-hierarquia-e-reversibilidade).
- Manuscrito, [§6.2 Propriedade linear](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#62-propriedade-linear): efeitos admitidos em `unitary`.
