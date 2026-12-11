# 2. Arquivos e declaração de versão

[Índice](README.md) · Anterior: [Estrutura léxica](01-estrutura-lexica.md) · Próximo: [Tipos e expressões](03-tipos-e-expressoes.md)

Um arquivo QF-HDL completo é uma declaração de versão seguida de declarações de quatro espécies: módulos, blocos unitários, malhas e implantações.

## Sintaxe

```ebnf
file        = version , { decl } ;
version     = "qfhdl" , decimal , ";" ;
decl        = module | unitary | fabric | deploy ;
```

## Semântica

**Versão.** O arquivo começa com exatamente uma declaração `qfhdl 0.1;`. A versão é comparada como texto: `0.10` não é `0.1`. Esta implementação aceita somente a versão 0.1 do núcleo.

**Declarações.** Depois da versão, as declarações podem aparecer em qualquer ordem e referir-se umas às outras independentemente da posição: uma implantação pode preceder o módulo e a malha que nomeia, e um módulo pode chamar um bloco unitário declarado depois dele.

| Declaração | Introduz | Capítulo |
|---|---|---|
| `module` | Um componente de computação, que pode alocar, medir e devolver resultados. | [4](04-modulos.md) |
| `unitary` | Uma operação unitária reutilizável e invertível com `adjoint`. | [5](05-unitarios-e-adjunto.md) |
| `fabric` | Um modelo de hardware: sítios, conexões, capacidades, durações e taxas de erro. | [9](09-malhas.md) |
| `deploy` | A associação de um módulo a uma malha, com seu Contrato de Síntese. | [10](10-implantacoes-e-contratos.md) |

**Espaços de nomes.** Módulos e blocos unitários compartilham um espaço de nomes (são os *callables* contados por `qf check`); malhas têm o seu. Um módulo e uma malha podem, portanto, ter o mesmo nome, embora isso raramente ajude a leitura. Dois callables ou duas malhas com o mesmo nome são um erro.

**Arquivos e extensão.** Por convenção, arquivos-fonte usam a extensão `.qfhdl`. Não há inclusão de outros arquivos: cada arquivo é uma unidade completa. Um arquivo só com a versão é válido e vazio.

## Regras e limites

- A declaração de versão é única e é a primeira coisa do arquivo, antes de qualquer declaração (comentários e espaços podem precedê-la).
- O número de versão é um decimal (`0.1`); um inteiro como `1` é erro de sintaxe.
- Uma versão diferente de `0.1` é um erro semântico, não sintático: o arquivo é analisado e os demais erros também são relatados.

## Diagnósticos

| Código | Quando |
|---|---|
| [E0001](17-diagnosticos.md#e0001--syntax-error) | Versão que não é um decimal; declaração que não começa com `module`, `unitary`, `fabric` ou `deploy`. |
| [E0005](17-diagnosticos.md#e0005--version-declaration) | Declaração de versão ausente, repetida ou fora do início. |
| [E1013](17-diagnosticos.md#e1013--duplicate-declaration) | Dois callables, ou duas malhas, com o mesmo nome. |
| [E1016](17-diagnosticos.md#e1016--unsupported-language-version) | Versão diferente de `0.1`. |

## Exemplo

As quatro espécies de declaração, em ordem inversa à de dependência:

<!-- file: layout.qfhdl -->
```qfhdl
qfhdl 0.1;

deploy Main on Line {
    require qubits <= 2;
}

module Main() -> bit {
    qubit q;
    Flip(q);
    let m = measure q;
    discard q;
    return m;
}

unitary Flip(qubit q) {
    x q;
}

fabric Line {
    sites 2;
    connect 0 <-> 1;
    native { x, measure };
}
```

```console
$ qf check layout.qfhdl
ok: 0 error(s), 0 warning(s); 2 callable(s), 1 fabric(s), 1 deployment(s)
```

Sem a declaração de versão, o compilador sugere a correção:

<!-- file: no-version.qfhdl -->
```qfhdl
module Empty() {
}
```

```console fails
$ qf check no-version.qfhdl
error[E0005]: missing version declaration
 --> no-version.qfhdl:1:1
  |
1 | module Empty() {
  | ^ expected `qfhdl 0.1;` here
  = note: complete files must begin with a single version declaration
  = rule: §11 file = version, { decl }
  = help (not verified): insert `qfhdl 0.1;`

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

<!-- edit: no-version.qfhdl | module Empty | qfhdl 0.2;\nmodule Empty -->

Com uma versão não suportada:

```console fails
$ qf check no-version.qfhdl
error[E1016]: unsupported language version `0.2`
 --> no-version.qfhdl:1:1
  |
1 | qfhdl 0.2;
  | ^^^^^^^^^ this implementation accepts `qfhdl 0.1;`
  = rule: §11 the core version is 0.1

failed: 1 error(s), 0 warning(s); 1 callable(s), 0 fabric(s), 0 deployment(s)
```

## Veja também

- Tutorial, [Lição 1 — O primeiro qubit](../../tutorial/pt-BR/01-primeiro-qubit.md).
- [CLI](16-cli.md#qf-check) para a saída de `qf check`.

## Especificação

- Manuscrito, [§11 Gramática preliminar](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#11-gramática-preliminar), decisão normativa (g) da revisão 4 sobre a versão.
