# Lição 3 — Qubits não se copiam nem se perdem

[Índice](README.md) · Anterior: [Emaranhamento](02-emaranhamento.md) · Próxima: [Medição e realimentação](04-medicao-e-realimentacao.md)

**Objetivo:** entender a regra de propriedade linear e aprender a ler um diagnóstico do compilador.

## O conceito

A física impõe duas restrições que linguagens clássicas não têm:

- **Não clonagem:** não existe operação que copie um estado quântico desconhecido.
- **Esquecer tem consequências:** um qubit emaranhado com outros não pode simplesmente sumir; o que acontece com ele afeta o estado conjunto.

A QF-HDL traduz essas restrições numa regra verificada pelo compilador, a **propriedade linear** (manuscrito §6.2): cada referência a um qubit tem exatamente um dono.
Todo qubit alocado precisa terminar de uma de duas formas: liberado com `discard` ou entregue a quem chamou com `return`.
Depois disso, a referência deixa de existir.

## Um qubit esquecido

O programa a seguir tem um erro de propósito:

<!-- file: leak.qfhdl -->
```qfhdl
// Lição 3: este programa tem um erro de propriedade de propósito.
qfhdl 0.1;

module Leak() -> bit {
    qubit a, b;
    h a;
    cx a, b;
    let result = measure a;
    discard a;
    return result;
}
```

```console fails
$ qf check leak.qfhdl
error[E1005]: qubit `b` is never released
  --> leak.qfhdl:5:14
   |
 5 |     qubit a, b;
   |              ^ allocated here
11 | }
   | - scope ends while it is still alive
   = note: ancillas must be closed explicitly with `discard` (or transferred with `return`)
   = rule: §6.2 linear ownership; §11
   = help (not verified): add `discard b;` before the end of the scope

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

Como ler um diagnóstico:

- **`error[E1005]`** é o código estável do problema. Códigos `E0xxx` são de sintaxe, `E1xxx` de propriedade e tipos, `E2xxx` de malhas e `E4xxx` de contratos de síntese.
- **`--> leak.qfhdl:5:14`** é o local: arquivo, linha 5, coluna 14.
- **Os trechos marcados** mostram onde o qubit nasceu e onde o escopo termina com ele ainda vivo.
- **`rule`** aponta a seção da especificação que define a regra.
- **`help (not verified)`** é uma sugestão de correção. A marca *not verified* é honesta: a sugestão resolve este erro, mas o compilador não garante que ela expresse o que você queria.

Para uma explicação mais longa de qualquer código, use `qf explain`:

```console
$ qf explain E1005
E1005 — qubit never released
§6.2 (rev. 4)

A qubit reaches the end of its scope alive without `discard` or `return`. Ancillas must be closed explicitly; dropping them silently could affect the joint state. The same holds for a qubit returned by a call: bind it with `let` and release it, never drop it with a bare call statement.
```

## Um qubit usado depois de liberado

<!-- file: reuse.qfhdl -->
```qfhdl
// Lição 3: um qubit descartado não pode ser usado de novo.
qfhdl 0.1;

module Reuse() -> bit {
    qubit q;
    let result = measure q;
    discard q;
    h q;
    return result;
}
```

```console fails
$ qf check reuse.qfhdl
error[E1001]: use of qubit `q` after it was discarded
 --> reuse.qfhdl:8:7
  |
7 |     discard q;
  |     ---------- discarded here
8 |     h q;
  |       ^ used here
  = note: qubit references are linear: after discard, transfer or return the capability no longer exists
  = rule: §6.2 linear ownership

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

Repare que medir **não** consome o qubit: depois de `measure q`, a referência continua válida (o qubit segue existindo, agora num estado de base).
Quem encerra a referência é o `discard`.

## Exercício

Corrija `leak.qfhdl` seguindo a sugestão do compilador e confira o resultado.

<!-- edit: leak.qfhdl | discard a; | discard a;\n    discard b; -->

<details>
<summary>Resposta</summary>

Acrescente `discard b;` depois de `discard a;`:

```console
$ qf check leak.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

Descartar `b` sem medi-lo é permitido: a decisão fica explícita no código, em vez de acontecer por esquecimento.

</details>

## Resumo

- Cada qubit tem um único dono e precisa terminar com `discard` ou `return` (E1005).
- Depois de `discard`, a referência não existe mais (E1001). Medir não encerra a referência.
- Diagnósticos têm código, local, regra da especificação e, às vezes, uma sugestão marcada como não verificada.
- `qf explain CÓDIGO` explica qualquer diagnóstico; `qf explain` sem argumento lista todos.
