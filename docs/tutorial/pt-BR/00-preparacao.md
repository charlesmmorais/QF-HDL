# Lição 0 — Preparação

[Índice](README.md) · Próxima: [O primeiro qubit](01-primeiro-qubit.md)

## Instalar a ferramenta `qf`

A QF-HDL é distribuída como código-fonte em Rust.
Você precisa do [Rust](https://www.rust-lang.org/tools/install) 1.85 ou mais recente e do Git.

```sh
git clone https://github.com/charlesmmorais/QF-HDL.git
cd QF-HDL
cargo install --path crates/qf-cli
```

O comando `cargo install` compila e instala o executável `qf` no seu `PATH`.
A primeira compilação leva alguns minutos.

> **Sem instalar:** dentro do repositório, `cargo run -q -p qf-cli -- <argumentos>` executa a mesma ferramenta.
> Neste tutorial, escrevemos sempre `qf`.

## Conferir a instalação

Abra um terminal na pasta dos programas do tutorial:

```sh
cd docs/tutorial/programs
```

Pergunte a versão e verifique o primeiro programa:

```console
$ qf --version
qf 0.1.0
$ qf check coin.qfhdl
ok: 0 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

`qf check` lê o programa, confere a gramática, os nomes, os tipos e as regras de propriedade dos qubits, e informa o que encontrou: aqui, um módulo chamável (*callable*), nenhuma malha (*fabric*) e nenhuma implantação (*deployment*).
Esses dois últimos conceitos aparecem nas lições 7 e 8.

A saída da ferramenta é em inglês, porque as mensagens e os códigos de diagnóstico seguem a especificação e são estáveis entre versões.
O tutorial explica cada saída em português.

## Um editor que entende QF-HDL (opcional)

O projeto inclui o **QF Studio**, um aplicativo de desktop com editor, visualização do circuito, da malha e do plano, e um modo Aprender com exercícios corrigidos.
Veja [`studio/README.md`](../../../studio/README.md) para compilar e abrir.
Também há um servidor de linguagem (`qf lsp`) para editores compatíveis com LSP.
Nenhum dos dois é necessário para este tutorial: um editor de texto comum basta.

## Resumo

- `qf --version` mostra a versão instalada.
- `qf check ARQUIVO` verifica um programa sem executá-lo.
