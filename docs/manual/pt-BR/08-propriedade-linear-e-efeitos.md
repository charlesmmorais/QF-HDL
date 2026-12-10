# 8. Propriedade linear e efeitos

[Índice](README.md) · Anterior: [Medição e controle](07-medicao-e-controle.md) · Próximo: [Malhas](09-malhas.md)

Referências a qubits são **lineares**: cada qubit tem exatamente um dono, não pode ser duplicado e não pode ser abandonado. Valores clássicos, ao contrário, podem ser copiados livremente. Cada instrução tem também um conjunto de **efeitos**, que delimita onde ela pode aparecer.

## Regras de propriedade

Cada regra abaixo é verificada na elaboração; a coluna da direita dá o diagnóstico de sua violação.

| # | Regra | Violação |
|---|---|---|
| 1 | `qubit q;` cria um qubit em \|0⟩, pertencente ao bloco que o declara. | — |
| 2 | Todo qubit precisa ser encerrado antes do fim de seu bloco, por `discard` ou por `return`. | [E1005](17-diagnosticos.md#e1005--qubit-never-released) |
| 3 | Depois de `discard`, de `return` ou de transferência a um parâmetro `in`, o nome não designa mais o qubit. | [E1001](17-diagnosticos.md#e1001--incompatible-uses-of-a-linear-qubit-reference) |
| 4 | Os operandos de uma operação são qubits distintos (`cx q, q` é inválido), inclusive os argumentos de uma chamada. | [E1002](17-diagnosticos.md#e1002--aliased-operands) |
| 5 | `measure` e `reset` não encerram o qubit. | — |
| 6 | Os ramos de um `if` de execução terminam com os mesmos qubits vivos. | [E1004](17-diagnosticos.md#e1004--branches-leave-different-resources) |
| 7 | As instruções de `parallel` atuam sobre qubits disjuntos. | [E1006](17-diagnosticos.md#e1006--overlapping-resources-in-parallel) |
| 8 | Um parâmetro `in` é encerrado pelo módulo chamado; um parâmetro `inout` volta vivo ao chamador. | [E1005](17-diagnosticos.md#e1005--qubit-never-released), [E1001](17-diagnosticos.md#e1001--incompatible-uses-of-a-linear-qubit-reference) |
| 9 | Um resultado `qubit` pertence ao escopo que o recebe com `let` e precisa ser encerrado; ignorá-lo numa chamada usada como instrução é perdê-lo. | [E1005](17-diagnosticos.md#e1005--qubit-never-released) |
| 10 | Quando um módulo devolve o qubit que recebeu com `in`, só o nome vinculado ao resultado o designa. | [E1001](17-diagnosticos.md#e1001--incompatible-uses-of-a-linear-qubit-reference) |

Por que a regra 2 é um erro, e não um descarte implícito: um qubit emaranhado que desaparece sem registro muda o estado conjunto dos demais. O diagnóstico E1005 traz a correção sugerida (`discard`), marcada como não verificada: ela elimina o erro, mas o compilador não sabe se expressa a intenção do autor.

## Efeitos

Cada instrução tem efeitos; os efeitos de um módulo são a união dos de suas instruções e são mostrados por `qf circuit`, na linha `effects:`.

| Letra | Nome na API | Significado | Produzido por |
|---|---|---|---|
| U | `unitary` | Evolução unitária | portas, chamadas a blocos `unitary` |
| A | `allocate` | Alocação/preparação | `qubit` |
| M | `measure` | Medição | `measure` |
| D | `discard_or_reset` | Descarte ou *reset* | `discard`, `reset` |
| C | `classical_control_or_wait` | Controle clássico ou espera | `if` sobre resultados de medição |
| Q | `quantum_communication` | Distribuição de pares ou transferência quântica | reservado; nenhuma instrução do núcleo |
| R | `reconfigure` | Reconfiguração | reservado; nenhuma instrução do núcleo |
| O | `simulator_observe` | Observação exclusiva de simulador | reservado; nenhuma instrução do núcleo |

Um bloco `unitary` admite somente U ([capítulo 5](05-unitarios-e-adjunto.md)). A observação de amplitudes (O) só será admitida em simuladores; num dispositivo físico, é o erro [E3001](17-diagnosticos.md#e3001--amplitude-inspection-on-a-physical-device).

## Limites da formalização

As regras acima são a especificação em prosa do julgamento Γc; Δ ⊢ stmt ⇒ Δ′ ! ε do manuscrito. As regras de inferência de cada instrução ainda não foram formalizadas e não há teorema de correção; a implementação de referência é testada contra os casos do manuscrito, o que não substitui a prova.

## Exemplo

Um módulo que respeita todas as regras:

<!-- file: ownership.qfhdl -->
```qfhdl
qfhdl 0.1;

module PassThrough(in qubit q) -> qubit {
    h q;
    return q;
}

module Owner() -> bit {
    qubit a, b;
    let c = PassThrough(a);
    cx c, b;
    let m = measure [c, b];
    discard c;
    reset b;
    discard b;
    return m[0];
}
```

```console
$ qf circuit ownership.qfhdl --module Owner
h a;
cx a, b;
m[0] = measure a;
m[1] = measure b;
discard a;
reset b;
discard b;
effects: UAMD
```

O circuito nomeia cada qubit pela alocação que o criou (`a`), não pelo vínculo que o designa no momento (`c`).

O mesmo módulo com três violações: o nome transferido reutilizado, operandos repetidos e um qubit esquecido:

<!-- file: ownership-errors.qfhdl -->
```qfhdl
qfhdl 0.1;

module PassThrough(in qubit q) -> qubit {
    h q;
    return q;
}

module Owner() -> bit {
    qubit a, b;
    let c = PassThrough(a);
    cx a, b;
    cx c, c;
    let m = measure c;
    discard c;
    return m;
}
```

```console fails
$ qf check ownership-errors.qfhdl
error[E1005]: qubit `b` is never released
  --> ownership-errors.qfhdl:9:14
   |
 9 |     qubit a, b;
   |              ^ allocated here
16 | }
   | - scope ends while it is still alive
   = note: ancillas must be closed explicitly with `discard` (or transferred with `return`)
   = rule: §6.2 linear ownership; §11
   = help (not verified): add `discard b;` before the end of the scope

error[E1001]: use of `a` after it was transferred with `in`
  --> ownership-errors.qfhdl:11:8
   |
10 |     let c = PassThrough(a);
   |     ----------------------- transferred here; the call's result now owns the qubit
11 |     cx a, b;
   |        ^ used here
   = note: qubit references are linear: use the name bound to the call's result instead
   = rule: §6.2 linear ownership

error[E1002]: qubit `a` is used twice in one `cx`
  --> ownership-errors.qfhdl:12:11
   |
12 |     cx c, c;
   |        - first use
12 |     cx c, c;
   |           ^ second use
   = note: operands of one operation must be distinct, e.g. control and target of `cx`
   = rule: §6.2 aliasing

failed: 3 error(s), 0 warning(s); 2 callable(s), 0 fabric(s), 0 deployment(s)
```

Para cada código, `qf explain` dá a explicação do catálogo:

```console
$ qf explain E1001
E1001 — incompatible uses of a linear qubit reference
§6.2

A qubit was used after its capability ended (discard, transfer with `in`, or return), or consumed twice. Qubit references are linear: they cannot be duplicated or used after transfer. After `let r = M(q);` with `in` parameter, `q` is consumed even when `M` returns that same qubit: only `r` names it.
```

## Veja também

- [Diagnósticos](17-diagnosticos.md) para o catálogo completo.
- Tutorial, [Lição 3 — Propriedade linear](../../tutorial/pt-BR/03-propriedade-linear.md).

## Especificação

- Manuscrito, [§6.2 Propriedade linear](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#62-propriedade-linear): julgamento, efeitos, diagnósticos e escopo formal (revisão 5).
- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar): `in`, `inout` e resultados de chamadas (revisão 6).
