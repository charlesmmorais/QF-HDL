# 16. Referência da linha de comando (`qf`)

[Índice](README.md) · Anterior: [Limites da implementação](15-limites.md) · Próximo: [Diagnósticos](17-diagnosticos.md)

`qf` é a ferramenta de linha de comando da QF-HDL. Cada subcomando lê arquivos, chama a API da implementação de referência e imprime texto para pessoas ou, com `--json`, um resultado JSON versionado para programas e agentes. Os textos de ajuda abaixo são a saída atual de `qf`: a suíte de testes os compara com a ferramenta a cada execução.

## Opções globais

```console
$ qf --help
The `qf` command-line tool for QF-HDL: check, run, build, verify, explain, oracle, import and export

Usage: qf [OPTIONS] <COMMAND>

Commands:
  check    Parse and check a source file; report every diagnostic
  circuit  Elaborate a module and print its logical circuit
  run      Simulate a module (exact distribution when tractable, plus seeded shots)
  build    Synthesize a deployment, verify the plan independently and write its QFC
  verify   Check a QFC file's integrity; with `--source`, rebuild it and compare
  explain  Explain a diagnostic code (`qf explain E1005`), or list them all
  oracle   Exact minimum CX count for a long-range CX on a line of qubits
  import   Translate an OpenQASM 3 or 2 program into QF-HDL
  export   Export a module (logical) or a deployment plan (physical) to OpenQASM 3
  mcp      Serve the Model Context Protocol over stdio (for AI agents)
  lsp      Serve the Language Server Protocol over stdio (for editors)
  help     Print this message or the help of the given subcommand(s)

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

```console
$ qf --version
qf [..]
```

`--json` e `--color` valem para todos os subcomandos e podem aparecer antes ou depois do nome do subcomando. Com `--color auto`, as cores são usadas quando a saída de erros é um terminal e a variável de ambiente `NO_COLOR` não está definida; `--json` nunca usa cores.

## Códigos de saída

| Código | Significado |
|---|---|
| 0 | Sucesso. |
| 1 | A entrada foi examinada e está errada: diagnósticos de erro, verificação não aprovada, reprodução divergente, tradução impossível. |
| 2 | O pedido não pôde ser atendido: uso incorreto, arquivo inexistente, seleção ambígua (por exemplo, vários módulos sem `--module`). |

Avisos (`W…`) não alteram o código de saída.

## Saída JSON

Com `--json`, a saída padrão contém um único documento JSON. O membro `schema` identifica o formato e sua versão; um consumidor deve rejeitar esquemas que não conhece.

| Comando | Esquema |
|---|---|
| `qf check` | `qf.check.v1` |
| `qf check --syntax-only` | `qf.syntax.v1` |
| `qf circuit` | `qf.circuit.v1` |
| `qf run` | `qf.run.v1` |
| `qf build` | `qf.build.v1` |
| `qf verify` | `qf.integrity.v1`; com `--source`, `qf.reproduce.v1` |
| `qf explain` | `qf.explain.v1` (lista sem código: vetor de entradas) |
| `qf oracle` | `qf.oracle.v1` |
| `qf import` | `qf.import.v1` |
| qualquer falha de uso | `qf.error.v1`, com `kind` e `message` |

A saída JSON de `qf export` ainda não traz o membro `schema`: contém `text` (o programa OpenQASM) e `report`.

Exemplo:

<!-- file: tiny.qfhdl -->
```qfhdl
qfhdl 0.1;

module Tiny() -> bit {
    qubit q;
    let m = measure q;
    discard q;
    return m;
}
```

```console
$ qf --json check tiny.qfhdl
{
  "schema": "qf.check.v1",
  "ok": true,
  "errors": 0,
  "warnings": 0,
  "diagnostics": [],
  "callables": [
    {
      "name": "Tiny",
      "kind": "module",
      "generics": [],
      "instances": [
        []
      ],
      "effects": [
        "allocate",
        "measure",
        "discard_or_reset"
      ],
      "ports": []
    }
  ],
  "fabrics": [],
  "deploys": []
}
```

## Subcomandos

### `qf check`

Analisa e verifica um arquivo e relata todos os diagnósticos ([capítulo 17](17-diagnosticos.md)). Com `--syntax-only`, verifica apenas a gramática.

```console
$ qf check --help
Parse and check a source file; report every diagnostic

Usage: qf check [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
      --syntax-only    Check the surface grammar only (no names, types, ownership or fabrics)
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

### `qf circuit`

Elabora um módulo e imprime seu circuito lógico, seguido da linha `effects:` ([capítulo 8](08-propriedade-linear-e-efeitos.md#efeitos)). Chamadas são expandidas, laços desenrolados e vetores decompostos.

```console
$ qf circuit --help
Elaborate a module and print its logical circuit

Usage: qf circuit [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
  -m, --module <MODULE>  Module to use (default: the only module of the file)
      --args <ARGS>      Generic arguments, e.g. `--args 4` or `--args 3,2`
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf run`

Simula um módulo no modelo ideal, sem ruído nem tempo. Quando tratável, calcula a distribuição exata (coluna `exact`) e sorteia `--shots` amostras com a semente `--seed`; a mesma semente reproduz as mesmas contagens. A semente padrão, 85961500, é a mesma do servidor MCP e do QF Studio: o mesmo programa, com os mesmos disparos e a mesma semente, dá as mesmas contagens nas três interfaces.

```console
$ qf run --help
Simulate a module (exact distribution when tractable, plus seeded shots)

Usage: qf run [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
  -m, --module <MODULE>  Module to use (default: the only module of the file)
      --args <ARGS>      Generic arguments, e.g. `--args 4` or `--args 3,2`
      --shots <SHOTS>    Number of shots to sample [default: 1024]
      --seed <SEED>      Seed of the sampler (runs are reproducible) [default: 85961500]
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf build`

Sintetiza uma implantação, verifica o plano escolhido com o verificador independente e escreve a evidência QFC. Encerra com o código 1 se o veredito não for `verified`. A semântica é descrita nos capítulos [10](10-implantacoes-e-contratos.md) (implantações), [11](11-resultados-de-sintese.md) (resultados), [12](12-verificador.md) (verificador) e [13](13-evidencia-qfc.md) (evidência).

```console
$ qf build --help
Synthesize a deployment, verify the plan independently and write its QFC

Usage: qf build [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
      --deploy <DEPLOY>  Deployment to build: `Module@Fabric` or a module name (default: the only one)
  -o, --output <OUTPUT>  Where to write the QFC (default: next to the source, `.qfc`)
      --no-qfc           Do not write a QFC file
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf verify`

Sem `--source`, confere a integridade de um arquivo QFC (esquema e hash). Com `--source`, reconstrói o plano a partir da fonte e exige um resultado idêntico, seção por seção.

```console
$ qf verify --help
Check a QFC file's integrity; with `--source`, rebuild it and compare

Usage: qf verify [OPTIONS] <QFC>

Arguments:
  <QFC>

Options:
      --source <SOURCE>  Source the QFC was built from: regenerate and require a byte-identical result
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf explain`

Explica um código de diagnóstico ou, sem argumento, lista o catálogo completo. Os códigos não diferenciam maiúsculas de minúsculas.

```console
$ qf explain --help
Explain a diagnostic code (`qf explain E1005`), or list them all

Usage: qf explain [OPTIONS] [CODE]

Arguments:
  [CODE]

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

### `qf oracle`

Calcula, por busca exaustiva, o número mínimo de CX para realizar um CX entre dois qubits de uma linha, com ou sem restauração da ordem final dos qubits. É o modelo restrito do Apêndice A.2 do manuscrito: CX entre vizinhos nos dois sentidos, sem outras portas.

```console
$ qf oracle --help
Exact minimum CX count for a long-range CX on a line of qubits

Usage: qf oracle [OPTIONS] --qubits <QUBITS> --control <CONTROL> --target <TARGET>

Options:
      --qubits <QUBITS>    Number of qubits on the line
      --control <CONTROL>
      --target <TARGET>
      --restore            Require the original qubit order at the end
      --json               Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>      When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help               Print help
  -V, --version            Print version
```

```console
$ qf oracle --qubits 3 --control 0 --target 2 --restore
min CX = 4 CX(q0 → q2) on a 3-qubit line, layout restored
  sequence    cx 0,1; cx 1,2; cx 0,1; cx 1,2
  breadth-first search over GF(2) linear reversible maps (exact) (89 states explored)
```

### `qf import`

Traduz OpenQASM 3.0 ou 2.0 para a QF-HDL ([capítulo 14](14-openqasm.md#importação)).

```console
$ qf import --help
Translate an OpenQASM 3 or 2 program into QF-HDL

Usage: qf import [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
      --module <MODULE>  Name of the generated module (default: from the file name)
  -o, --output <OUTPUT>  Where to write the QF-HDL source (default: standard output)
      --json             Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>    When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help             Print help
  -V, --version          Print version
```

### `qf export`

Traduz um módulo (exportação lógica) ou o plano físico de uma implantação para OpenQASM 3.0 ([capítulo 14](14-openqasm.md#exportação-lógica)).

```console
$ qf export --help
Export a module (logical) or a deployment plan (physical) to OpenQASM 3

Usage: qf export [OPTIONS] <FILE>

Arguments:
  <FILE>

Options:
  -m, --module <MODULE>   Module to use (default: the only module of the file)
      --args <ARGS>       Generic arguments, e.g. `--args 4` or `--args 3,2`
      --deploy <DEPLOY>   Export the physical plan of this deployment instead of a module
      --physical          Export the physical plan of the only deployment
      --require-verified  Physical export only: refuse a plan the independent verifier could not decide (inconclusive), not only a refuted one
      --reset             Emit `reset` after the declaration (QF-HDL allocates qubits in |0⟩)
  -o, --output <OUTPUT>
      --json              Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>     When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help              Print help
  -V, --version           Print version
```

### `qf mcp`

Atende o *Model Context Protocol* pela entrada e saída padrão, para agentes de IA. Expõe as ferramentas `qfhdl_check`, `qfhdl_circuit`, `qfhdl_run`, `qfhdl_build`, `qfhdl_reproduce`, `qfhdl_explain`, `qfhdl_oracle`, `qfhdl_import_openqasm` e `qfhdl_export_openqasm`, que chamam a mesma API da linha de comando.

```console
$ qf mcp --help
Serve the Model Context Protocol over stdio (for AI agents)

Usage: qf mcp [OPTIONS]

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

### `qf lsp`

Atende o *Language Server Protocol* pela entrada e saída padrão, para editores: diagnósticos, informações ao passar o cursor, navegação até definições, símbolos do documento, completação e ações de correção.

```console
$ qf lsp --help
Serve the Language Server Protocol over stdio (for editors)

Usage: qf lsp [OPTIONS]

Options:
      --json           Print the versioned JSON result instead of text (for scripts and agents)
      --color <COLOR>  When to use colors in text output [default: auto] [possible values: auto, always, never]
  -h, --help           Print help
  -V, --version        Print version
```

## Veja também

- Tutorial, [Lição 0 — Preparação](../../tutorial/pt-BR/00-preparacao.md) para a instalação.

## Especificação

- Manuscrito, [§12 Motor Rust e arquitetura de compilação](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#12-motor-rust-e-arquitetura-de-compilação) e [§13 MCP interno](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#13-mcp-interno-tornar-o-motor-nativamente-acessível-à-ia).
