# 6. Portas

[Índice](README.md) · Anterior: [Blocos unitários e adjunto](05-unitarios-e-adjunto.md) · Próximo: [Medição e controle](07-medicao-e-controle.md)

O núcleo da QF-HDL tem um conjunto fixo de portas. Seus nomes são palavras reservadas; portas parametrizadas definidas pelo usuário ficam fora do núcleo, e composições se escrevem como blocos `unitary`.

## Sintaxe

```ebnf
gate        = gate_name , [ "(" , expr , { "," , expr } , ")" ] ,
              operand , { "," , operand } , ";" ;
gate_name   = "h" | "x" | "y" | "z" | "s" | "t" | "rx" | "ry" |
              "rz" | "cx" | "cz" | "swap" | "reset" ;
```

## Conjunto padrão

As matrizes usam a base computacional; numa porta de dois qubits, o primeiro operando é o fator da esquerda, na ordem |00⟩, |01⟩, |10⟩, |11⟩. As rotações seguem a convenção R_a(θ) = exp(−iθσ_a/2), com θ em radianos.

| Porta | Operandos | Parâmetros | Matriz |
|---|---|---|---|
| `h` | 1 | — | (1/√2) [[1, 1], [1, −1]] |
| `x` | 1 | — | [[0, 1], [1, 0]] |
| `y` | 1 | — | [[0, −i], [i, 0]] |
| `z` | 1 | — | [[1, 0], [0, −1]] |
| `s` | 1 | — | [[1, 0], [0, i]] |
| `t` | 1 | — | [[1, 0], [0, e^(iπ/4)]] |
| `rx(θ)` | 1 | 1 | [[cos(θ/2), −i·sen(θ/2)], [−i·sen(θ/2), cos(θ/2)]] |
| `ry(θ)` | 1 | 1 | [[cos(θ/2), −sen(θ/2)], [sen(θ/2), cos(θ/2)]] |
| `rz(θ)` | 1 | 1 | [[e^(−iθ/2), 0], [0, e^(iθ/2)]] |
| `cx` | 2 (controle, alvo) | — | [[1,0,0,0], [0,1,0,0], [0,0,0,1], [0,0,1,0]] |
| `cz` | 2 | — | diag(1, 1, 1, −1) |
| `swap` | 2 | — | [[1,0,0,0], [0,0,1,0], [0,1,0,0], [0,0,0,1]] |
| `reset` | 1 | — | não unitária: leva o qubit a \|0⟩ ([capítulo 7](07-medicao-e-controle.md#reset)) |

As adjuntas S† = diag(1, −i) e T† = diag(1, e^(−iπ/4)) aparecem como `sdg` e `tdg` em circuitos elaborados; na fonte, obtêm-se com `adjoint` ([capítulo 5](05-unitarios-e-adjunto.md)).

## Semântica

**Parâmetros.** Os ângulos são expressões constantes de elaboração, inteiras ou reais, e precisam ser finitos: `rz(pi / 4) q;`, `ry(2 * pi / N) q;`. Um ângulo não pode depender de medição.

**Operandos e difusão.** Cada operando é um qubit, um elemento de vetor ou um vetor inteiro. Quando há vetores, a porta é aplicada elemento a elemento: todos os vetores precisam ter o mesmo tamanho e um operando escalar é repetido em cada aplicação. Assim, `h q;` aplica H a cada elemento de `q`, `cx a, b;` aplica `cx a[i], b[i]` e `cx ctl, tgt;`, com `ctl` escalar, aplica `cx ctl, tgt[i]` para cada i. Os operandos de cada aplicação precisam ser qubits distintos.

**Efeito.** Toda porta, exceto `reset`, tem o efeito U e pode aparecer em blocos `unitary`. `reset` tem o efeito D.

**Malhas.** Numa implantação, cada porta precisa ser uma capacidade nativa da malha (`native { h, cx, … }`) ou ser realizável pelo sintetizador; `s` e `t` cobrem também `sdg` e `tdg` ([capítulo 9](09-malhas.md)).

## Regras e limites

- O número de parâmetros e de operandos de cada porta é verificado semanticamente, não pela gramática.
- Um nome de porta não pode nomear variável, módulo ou bloco.

## Diagnósticos

| Código | Quando |
|---|---|
| [E1002](17-diagnosticos.md#e1002--aliased-operands) | O mesmo qubit em dois operandos de uma aplicação, como `cx q, q`. |
| [E1010](17-diagnosticos.md#e1010--constant-expression-required) | Ângulo que depende de medição. |
| [E1014](17-diagnosticos.md#e1014--type-mismatch) | Ângulo não numérico ou infinito; vetores de tamanhos diferentes; operando que não é qubit. |
| [E1015](17-diagnosticos.md#e1015--wrong-number-of-operands-or-parameters) | Número errado de parâmetros ou de operandos. |

## Exemplo

Difusão sobre vetores e um escalar repetido:

<!-- file: gates.qfhdl -->
```qfhdl
qfhdl 0.1;

module Fanout() -> bit[3] {
    qubit ctl, tgt[3];
    h ctl;
    cx ctl, tgt;
    rz(pi / 2) tgt;
    ry(-pi / 2) tgt[0];
    let m = measure tgt;
    discard ctl;
    discard tgt;
    return m;
}
```

```console
$ qf circuit gates.qfhdl
h ctl;
cx ctl, tgt[0];
cx ctl, tgt[1];
cx ctl, tgt[2];
rz(1.570796) tgt[0];
rz(1.570796) tgt[1];
rz(1.570796) tgt[2];
ry(-1.570796) tgt[0];
m[0] = measure tgt[0];
m[1] = measure tgt[1];
m[2] = measure tgt[2];
discard ctl;
discard tgt[0];
discard tgt[1];
discard tgt[2];
effects: UAMD
```

Aridade e operandos repetidos:

<!-- file: gate-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module Wrong() {
    qubit a, b[2], c[3];
    rz a;
    cx a, a;
    cx b, c;
    discard a;
    discard b;
    discard c;
}
```

```console fails
$ qf check gate-errors.qfhdl
error[E1015]: `rz` takes 1 parameter(s), found 0
 --> gate-errors.qfhdl:5:5
  |
5 |     rz a;
  |     ^^^^^ wrong number of parameters
  = rule: §11 arity is semantic

error[E1002]: qubit `a` is used twice in one `cx`
 --> gate-errors.qfhdl:6:11
  |
6 |     cx a, a;
  |        - first use
6 |     cx a, a;
  |           ^ second use
  = note: operands of one operation must be distinct, e.g. control and target of `cx`
  = rule: §6.2 aliasing

error[E1014]: operands of different lengths cannot be broadcast
 --> gate-errors.qfhdl:7:5
  |
7 |     cx b, c;
  |     ^^^^^^^^ array operands must have equal length
  = rule: §11 operands

failed: 3 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- [Blocos unitários e adjunto](05-unitarios-e-adjunto.md).
- Tutorial, [Lição 2 — Emaranhamento](../../tutorial/pt-BR/02-emaranhamento.md).

## Especificação

- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): conjunto de portas e aridade semântica.
- Manuscrito, [§6.1 Estado](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#61-estado): evolução unitária.
