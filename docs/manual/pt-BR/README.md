# Manual de referência da QF-HDL 0.1

[English](../en/README.md)

Este manual é a referência da linguagem QF-HDL 0.1 e de sua implementação de referência: para cada construção, diz a sintaxe, o significado, as regras, os limites e os diagnósticos. Consulte-o para responder a perguntas como "o que exatamente faz `inout`?" ou "que erro recebo se esquecer um `discard`?".

| Documento | Para quê |
|---|---|
| [Tutorial](../../tutorial/pt-BR/README.md) | Aprender, lição por lição. |
| Este manual | Consultar regras exatas. |
| Manuscrito de pesquisa | Especificação normativa, fundamentos e justificativas. |

Em caso de divergência, o manuscrito é normativo; uma divergência é um defeito deste manual ou da implementação e deve ser [relatada](https://github.com/charlesmmorais/QF-HDL/issues).

## Capítulos

**Linguagem**

1. [Estrutura léxica](01-estrutura-lexica.md)
2. [Arquivos e declaração de versão](02-arquivos-e-versao.md)
3. [Tipos e expressões](03-tipos-e-expressoes.md)
4. [Módulos, parâmetros e chamadas](04-modulos.md)
5. [Blocos unitários e `adjoint`](05-unitarios-e-adjunto.md)
6. [Portas](06-portas.md)
7. [Medição, descarte, `reset` e controle](07-medicao-e-controle.md)
8. [Propriedade linear e efeitos](08-propriedade-linear-e-efeitos.md)
9. [Malhas (`fabric`)](09-malhas.md)

**Síntese e evidência**

10. [Implantações e Contratos de Síntese](10-implantacoes-e-contratos.md)
11. [Resultados de síntese e rótulos de qualidade](11-resultados-de-sintese.md)
12. [Verificador independente e vereditos](12-verificador.md)
13. [Evidência QFC: `qf build`, `qf verify` e reprodução](13-evidencia-qfc.md)

**Interoperabilidade e ferramentas**

14. [Importação e exportação OpenQASM](14-openqasm.md)
15. [Limites da implementação](15-limites.md)
16. [Referência da linha de comando](16-cli.md)

**Apêndices**

17. [Diagnósticos](17-diagnosticos.md)
18. [Glossário](18-glossario.md)

## Convenções

- **Sintaxe.** Os trechos de gramática são excertos literais da EBNF do manuscrito (§11): a suíte de testes rejeita qualquer produção que não esteja lá. Lexemas entre barras são expressões regulares.
- **Exemplos.** Todo exemplo é um arquivo completo. Os blocos `console` mostram comandos `qf` seguidos de sua saída exata; a suíte de testes executa cada comando e compara a saída, de modo que nenhum exemplo deste manual está desatualizado em relação à implementação. `[..]` numa saída representa um trecho variável, como um número de versão.
- **Mensagens.** As mensagens das ferramentas e os títulos dos diagnósticos são em inglês, nas duas versões do manual.
- **Estrutura dos capítulos.** Sintaxe, semântica, regras e limites, diagnósticos, exemplo, referências cruzadas e, por fim, a seção *Especificação*, que concentra os links para o manuscrito.
- **Versões.** O manual descreve a versão 0.1 da linguagem e a implementação de referência no mesmo commit. As versões em português e em inglês têm os mesmos capítulos e os mesmos exemplos, conferidos pela suíte de testes. A versão em português é escrita primeiro; a inglesa é sua tradução.

## Contribuir

Altere as duas versões no mesmo pull request. Para atualizar as saídas depois de uma mudança intencional nas ferramentas, rode `QF_DOCS_BLESS=1 cargo test -p qf-cli --test manual` e revise o diff; sem a variável, o teste falha em qualquer divergência. Veja o [guia de contribuição](../../../CONTRIBUTING.md).

## Especificação

- [Manuscrito de pesquisa (português, normativo)](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md)
- [Research manuscript (inglês, tradução)](../../spec/QF-HDL-v0.1-Research-Manuscript.md)
