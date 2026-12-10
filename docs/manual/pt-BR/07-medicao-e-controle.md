# 7. Medição, descarte, `reset` e controle

[Índice](README.md) · Anterior: [Portas](06-portas.md) · Próximo: [Propriedade linear e efeitos](08-propriedade-linear-e-efeitos.md)

Este capítulo trata das instruções não unitárias (`measure`, `discard`, `reset`) e das estruturas de controle (`if`, `for`, `parallel`).

## Sintaxe

```ebnf
stmt        = qdecl | let | gate | call | cond | loop | par | ret | discard ;
```

```ebnf
let         = "let" , id , "=" , ("measure" , operand | call_expr | expr) , ";" ;
cond        = "if" , expr , block , [ "else" , block ] ;
loop        = "for" , id , "in" , expr , ".." , expr , block ;
par         = "parallel" , block ;
discard     = "discard" , operand , ";" ;
```

`reset` tem a forma de uma porta sem parâmetros (`reset q;`), conforme a regra `gate` do [capítulo 6](06-portas.md#sintaxe).

## Semântica

### `measure`

`let m = measure q;` mede na base Z e vincula o resultado clássico a `m`. Com um qubit ou um elemento, `m` é um `bit`; com um vetor ou uma lista (`measure [a, b]`), é um `bit[N]` cujos elementos seguem a ordem dos operandos. A medição **não** consome o qubit: ele continua vivo, no estado condicionado ao resultado, e ainda precisa ser liberado. Efeito M.

### `discard`

`discard q;` encerra a capacidade sobre o qubit ou vetor: o qubit é removido do estado conjunto (traço parcial). Depois do descarte, o nome não pode ser usado. O descarte é sempre explícito: um qubit que chega vivo ao fim de seu bloco é um erro, não um descarte implícito, porque abandonar um qubit emaranhado altera o estado dos demais. Efeito D.

### `reset`

`reset q;` leva o qubit a |0⟩ e o mantém vivo: ρ′ = |0⟩⟨0| ⊗ Tr_q(ρ). Se o qubit estava emaranhado, os demais ficam no estado reduzido correspondente. Efeito D; não é admitido em `unitary` nem invertível com `adjoint`.

### `if`

A condição é uma expressão booleana.

- **Condição constante** (só constantes de elaboração): o ramo escolhido é elaborado e o outro é ignorado, sem custo em tempo de execução.
- **Condição de execução** (depende de medição): os dois ramos são elaborados e o circuito contém um desvio clássico (efeito C); o plano espera o resultado antes de prosseguir. Os dois ramos partem do mesmo estado de propriedade e precisam terminar de forma compatível: um qubit encerrado num ramo precisa ser encerrado no outro. Qubits alocados dentro de um ramo pertencem a ele.

`else` é opcional; sem ele, o ramo falso é vazio.

### `for`

`for i in a..b { … }` repete o corpo para i = a, a + 1, …, b − 1 (intervalo semiaberto). Os limites são inteiros constantes de elaboração; se b ≤ a, o corpo não é executado. O laço é desenrolado na elaboração: `i` é uma constante em cada iteração e pode aparecer em índices, ângulos e argumentos genéricos.

### `parallel`

`parallel { … }` afirma que as instruções do bloco atuam sobre qubits dois a dois distintos, e o compilador verifica essa afirmação. O bloco não altera o resultado do programa. A execução simultânea efetiva depende ainda da malha e do escalonamento.

## Regras e limites

- Uma condição constante precisa ser `bool`; um inteiro não é aceito como condição.
- Em tempo de execução só existem inteiros e booleanos ([capítulo 3](03-tipos-e-expressoes.md#expressões)).
- Limites de laço, como índices, não podem depender de medição.

## Diagnósticos

| Código | Quando |
|---|---|
| [E1001](17-diagnosticos.md#e1001--incompatible-uses-of-a-linear-qubit-reference) | Uso de um qubit depois de `discard`. |
| [E1004](17-diagnosticos.md#e1004--branches-leave-different-resources) | Ramos de um `if` de execução terminam com recursos diferentes. |
| [E1006](17-diagnosticos.md#e1006--overlapping-resources-in-parallel) | Instruções de `parallel` compartilham um qubit. |
| [E1010](17-diagnosticos.md#e1010--constant-expression-required) | Limite de laço que depende de medição. |
| [E1014](17-diagnosticos.md#e1014--type-mismatch) | Condição constante que não é `bool`; limites de laço não inteiros. |
| [E1019](17-diagnosticos.md#e1019--effect-not-allowed-in-unitary) | `measure`, `discard`, `reset` ou `if` de execução dentro de `unitary`. |

## Exemplo

Realimentação: a primeira medição decide uma correção, de modo que `q` termina sempre em 0; `reset` reaproveita um qubit; `for` e `parallel` preparam um vetor:

<!-- file: feedback.qfhdl -->
```qfhdl
qfhdl 0.1;

module Feedback() -> bit[3] {
    qubit q, aux, r[2];
    h q;
    let first = measure q;
    if first == 1 {
        x q;
    } else {
        x aux;
    }
    reset aux;
    for i in 0..2 { h r[i]; }
    parallel {
        x r[0];
        z r[1];
    }
    let m = measure [q, aux, r[0]];
    discard q;
    discard aux;
    discard r;
    return m;
}
```

```console
$ qf circuit feedback.qfhdl
h q;
first = measure q;
if (first == 1) {
    x q;
} else {
    x aux;
}
reset aux;
h r[0];
h r[1];
x r[0];
z r[1];
m[0] = measure q;
m[1] = measure aux;
m[2] = measure r[0];
discard q;
discard aux;
discard r[0];
discard r[1];
effects: UAMDC
$ qf run feedback.qfhdl --shots 200
outcome m[0] m[1] m[2]  200 shots, seed 85961500
  000      104  █████████████████████                     exact 0.500000
  001       96  ███████████████████                       exact 0.500000
note: ideal model: no noise, no timing
```

Ramos incompatíveis, `parallel` sobreposto e limite de laço medido:

<!-- file: control-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module Wrong() {
    qubit a, b;
    let m = measure a;
    if m == 1 { discard b; }
    parallel {
        h a;
        x a;
    }
    for i in 0..m { h a; }
    discard a;
}
```

```console fails
$ qf check control-errors.qfhdl
error[E1004]: branches leave qubit `b` in different states
 --> control-errors.qfhdl:6:5
  |
6 |     if m == 1 { discard b; }
  |     ^^^^^^^^^^^^^^^^^^^^^^^^ the branches of this `if` disagree
6 |     if m == 1 { discard b; }
  |                 ---------- its capability ends here in only one branch
  = note: both branches must end the qubit, or neither
  = rule: §6.2 mutually exclusive branches return compatible resources

error[E1006]: `parallel` statements overlap on qubit `a`
 --> control-errors.qfhdl:9:9
  |
8 |         h a;
  |         ---- and here
9 |         x a;
  |         ^^^^ uses it here
  = rule: §5.5 parallel requires distinct resources

error[E1010]: a loop bound must be a compile-time constant
  --> control-errors.qfhdl:11:17
   |
11 |     for i in 0..m { h a; }
   |                 ^ depends on a measurement result
   = rule: §11: elaborated statically

failed: 3 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- [Propriedade linear e efeitos](08-propriedade-linear-e-efeitos.md).
- Tutorial, [Lição 4 — Medição e realimentação](../../tutorial/pt-BR/04-medicao-e-realimentacao.md).

## Especificação

- Manuscrito, [§5.3 Controle dinâmico](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#53-controle-dinâmico) e [§5.5 Parametrização](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#55-parametrização).
- Manuscrito, [§6.1 Estado](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#61-estado): medida, *reset* e descarte.
- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): decisões normativas (d) e (e).
