# QF-HDL tutorial · Tutorial QF-HDL

**From zero to verified architecture** · **Do zero à arquitetura verificada**

| | |
|---|---|
| [**English track**](en/README.md) | Eleven short lessons, from the first qubit to comparing quantum architectures and reading verifiable compilation evidence. |
| [**Trilha em português**](pt-BR/README.md) | Onze lições curtas, do primeiro qubit à comparação de arquiteturas quânticas e à leitura de evidências de compilação verificáveis. |

For exact rules, see the reference manual · Para regras exatas, veja o manual de referência: [English](../manual/en/README.md) · [Português](../manual/pt-BR/README.md).

Both tracks share the programs in [`programs/`](programs/).
Every command shown in either language is executed by the test suite ([`crates/qf-cli/tests/tutorial.rs`](../../crates/qf-cli/tests/tutorial.rs)), which requires the printed output to match exactly, and both languages must run the same commands.

As duas trilhas usam os programas de [`programs/`](programs/).
Todos os comandos mostrados, nas duas línguas, são executados pela suíte de testes, que exige saída idêntica à impressa no texto; as duas versões precisam executar os mesmos comandos.

## Writing or changing a lesson

- A `qfhdl` block preceded by `<!-- file: NAME -->` must match `programs/NAME` (comments may be translated).
- A `console` block lists `$ qf …` commands followed by their exact output; use ```` ```console fails ```` when the commands must fail.
- `<!-- edit: FILE | OLD | NEW -->` applies, in the test, the edit the reader is asked to make (`\n` is a line break).
- Run `cargo test -p qf-cli --test tutorial` before opening a pull request.
