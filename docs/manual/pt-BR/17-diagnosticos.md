# 17. Apêndice: diagnósticos

[Índice](README.md) · Anterior: [CLI](16-cli.md) · Próximo: [Glossário](18-glossario.md)

Este apêndice lista todos os códigos do catálogo da implementação de referência, na ordem do catálogo. O título de cada entrada é o título que `qf` imprime, em inglês; a suíte de testes compara a lista com o catálogo (`crates/qf-semantics/src/codes.rs`) e falha se faltar um código ou se um título mudar.

Códigos `E` são erros: impedem elaboração, síntese e simulação. Códigos `W` são avisos: não impedem, mas ficam registrados nas evidências. O primeiro dígito do número indica a área: `E0` sintaxe, `E1` nomes, tipos e propriedade, `E2` malhas, `E3` backends, `E4` implantações e Contratos de Síntese.

`qf explain CÓDIGO` imprime a explicação de um código; `qf explain` sem argumento lista o catálogo.

```console
$ qf explain W2006
W2006 — untimed reconfiguration
§7.1 (rev. 4)

The fabric has switchable couplers and durations but no `duration configure`; plans that reconfigure cannot be timed.
```

## Sintaxe (E0xxx)

### E0001 — syntax error

O texto não segue a gramática do núcleo (§11). A mensagem indica o símbolo esperado; quando o símbolo encontrado é uma palavra reservada, uma nota o diz.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 1](01-estrutura-lexica.md), [capítulo 2](02-arquivos-e-versao.md), [capítulo 3](03-tipos-e-expressoes.md).

### E0002 — unterminated block comment

Um comentário `/*` nunca é fechado com `*/`.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 1](01-estrutura-lexica.md).

### E0003 — invalid number

Um literal numérico tem sufixo inválido (as únicas unidades de tempo são `ns`, `us`, `ms` e `s`) ou está fora do domínio: inteiro acima de 64 bits, tempo que não é número inteiro de picossegundos.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 1](01-estrutura-lexica.md), [capítulo 3](03-tipos-e-expressoes.md).

### E0004 — unexpected character

Um caractere fora da gramática léxica. Identificadores são ASCII; outros textos só aparecem em comentários.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 1](01-estrutura-lexica.md).

### E0005 — version declaration

Arquivos completos começam com exatamente uma declaração `qfhdl 0.1;`.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 2](02-arquivos-e-versao.md).

## Nomes, tipos e propriedade (E1xxx)

### E1001 — incompatible uses of a linear qubit reference

Um qubit foi usado depois de encerrada sua capacidade (descarte, transferência com `in` ou `return`), ou consumido duas vezes. Referências a qubits são lineares: não se duplicam nem se usam depois de transferidas. Depois de `let r = M(q);` com parâmetro `in`, `q` está consumido mesmo que `M` devolva esse mesmo qubit: só `r` o designa.

Origem no manuscrito: §6.2. Veja: [capítulo 8](08-propriedade-linear-e-efeitos.md), [capítulo 4](04-modulos.md).

### E1002 — aliased operands

O mesmo qubit aparece mais de uma vez numa operação, como em `cx q, q`. Controle e alvo precisam ser distintos.

Origem no manuscrito: §6.2. Veja: [capítulo 8](08-propriedade-linear-e-efeitos.md), [capítulo 6](06-portas.md).

### E1003 — adjoint of a non-unitary operation

`adjoint` só se aplica a blocos `unitary`. Medição, *reset*, perda e descarte não são invertíveis em geral.

Origem no manuscrito: §6.2. Veja: [capítulo 5](05-unitarios-e-adjunto.md).

### E1004 — branches leave different resources

Ramos mutuamente exclusivos precisam terminar com propriedade compatível: um qubit encerrado num ramo precisa ser encerrado também no outro.

Origem no manuscrito: §6.2. Veja: [capítulo 7](07-medicao-e-controle.md), [capítulo 8](08-propriedade-linear-e-efeitos.md).

### E1005 — qubit never released

Um qubit chega vivo ao fim de seu escopo sem `discard` nem `return`. Ancillas precisam ser encerradas explicitamente; abandoná-las em silêncio poderia afetar o estado conjunto. O mesmo vale para um qubit devolvido por uma chamada: vincule-o com `let` e libere-o, nunca o perca numa chamada usada como instrução.

Origem no manuscrito: §6.2 (rev. 4). Veja: [capítulo 8](08-propriedade-linear-e-efeitos.md), [capítulo 4](04-modulos.md).

### E1006 — overlapping resources in `parallel`

As instruções de `parallel { … }` precisam atuar sobre qubits dois a dois distintos.

Origem no manuscrito: §5.5 (rev. 4). Veja: [capítulo 7](07-medicao-e-controle.md).

### E1007 — recursive call

Chamadas a módulos e a blocos unitários são expandidas na elaboração; recursão não tem elaboração finita.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 4](04-modulos.md), [capítulo 5](05-unitarios-e-adjunto.md).

### E1008 — index out of bounds

Um índice foi elaborado para um valor fora do tamanho declarado.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 3](03-tipos-e-expressoes.md).

### E1009 — undefined name

O nome não está declarado no escopo.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 3](03-tipos-e-expressoes.md), [capítulo 4](04-modulos.md).

### E1010 — constant expression required

Tamanhos, índices, limites de laço, argumentos genéricos e parâmetros de portas precisam ser elaborados estaticamente como constantes. Também cobre divisão por zero, transbordamento e vetores acima do limite de elaboração.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 3](03-tipos-e-expressoes.md), [capítulo 7](07-medicao-e-controle.md), [capítulo 15](15-limites.md).

### E1011 — invalid `return`

`return` precisa ser a última instrução do corpo de um módulo e coincidir com o tipo de resultado declarado; módulos sem tipo de resultado não devolvem valor.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 4](04-modulos.md).

### E1012 — missing `return`

Um módulo com tipo de resultado precisa terminar com `return`.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 4](04-modulos.md).

### E1013 — duplicate declaration

Um nome ou rótulo de porta é declarado duas vezes no mesmo escopo.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 2](02-arquivos-e-versao.md), [capítulo 3](03-tipos-e-expressoes.md).

### E1014 — type mismatch

Uma expressão ou operando tem tipo incompatível com seu uso.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 3](03-tipos-e-expressoes.md), [capítulo 10](10-implantacoes-e-contratos.md).

### E1015 — wrong number of operands or parameters

A aridade de portas e chamadas é verificada semanticamente, não pela gramática, inclusive os argumentos genéricos de uma chamada: um módulo genérico é instanciado explicitamente, `Ghz<3>(q)`.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 6](06-portas.md), [capítulo 4](04-modulos.md).

### E1016 — unsupported language version

A versão do núcleo da linguagem é 0.1.

Origem no manuscrito: §11 (rev. 4). Veja: [capítulo 2](02-arquivos-e-versao.md).

### E1017 — duplicate port label

Rótulos exportados com `@port(rótulo)` precisam ser únicos em cada módulo.

Origem no manuscrito: §7.2 (rev. 4). Veja: [capítulo 4](04-modulos.md).

### E1018 — classical parameter outside the core

Um parâmetro clássico (`bit`, `uint` ou `bool`) não tem fonte de valores: um módulo de nível superior não tem quem o forneça (use um parâmetro genérico `const`), e blocos `unitary` recebem somente qubits (portas parametrizadas definidas pelo usuário ficam fora do núcleo). Desde a revisão 6, chamadas a módulos genéricos e a módulos com resultado fazem parte do núcleo: `Ghz<3>(q);` e `let r = Teleport(q);`.

Origem no manuscrito: §11 (rev. 4, narrowed in rev. 6). Veja: [capítulo 4](04-modulos.md), [capítulo 5](05-unitarios-e-adjunto.md).

### E1019 — effect not allowed in `unitary`

Um bloco `unitary` admite somente o efeito U: nada de alocação, medição, descarte ou *reset*, controle clássico, comunicação, reconfiguração ou observação.

Origem no manuscrito: §6.2. Veja: [capítulo 5](05-unitarios-e-adjunto.md), [capítulo 8](08-propriedade-linear-e-efeitos.md).

### E1020 — elaboration limit exceeded

A elaboração desenrola laços `for` e expande chamadas; ela para depois de 1 048 576 passos (instruções, iterações de laço e operações emitidas), para que uma fonte curta não esgote tempo ou memória no verificador, no servidor de linguagem ou no servidor MCP. Reduza os intervalos dos laços ou o tamanho dos registros, ou divida o cálculo.

Origem no manuscrito: §11 (rev. 7). Veja: [capítulo 15](15-limites.md), [capítulo 7](07-medicao-e-controle.md).

## Malhas (E2xxx, W2xxx)

### E2001 — interaction without viable realization

A malha não oferece realização para esta operação: porta não nativa e não decomponível, ou sítios sem conexão.

Origem no manuscrito: §6.2. Veja: [capítulo 9](09-malhas.md), [capítulo 10](10-implantacoes-e-contratos.md), [capítulo 11](11-resultados-de-sintese.md).

### E2002 — coupler does not exist

Uma reconfiguração refere-se a um acoplador que a malha não declara.

Reservado: a implementação de referência ainda não emite este código.

Origem no manuscrito: §6.2. Veja: [capítulo 9](09-malhas.md).

### E2003 — invalid fabric declaration

Índices de sítio fora do intervalo, laços, arestas repetidas, número de sítios não positivo ou valores inválidos de duração ou erro.

Origem no manuscrito: §7.1 (rev. 4). Veja: [capítulo 9](09-malhas.md), [capítulo 15](15-limites.md).

### W2004 — duplicate capability

Uma capacidade aparece mais de uma vez em `native { … }`.

Origem no manuscrito: §7.1 (rev. 4). Veja: [capítulo 9](09-malhas.md).

### W2005 — value for a non-native capability

Um `duration` ou `error` refere-se a uma capacidade que a malha não oferece; o valor nunca é usado.

Origem no manuscrito: §7.1 (rev. 4). Veja: [capítulo 9](09-malhas.md).

### W2006 — untimed reconfiguration

A malha tem acopladores comutáveis e durações, mas não `duration configure`; planos que reconfiguram não podem ser cronometrados.

Origem no manuscrito: §7.1 (rev. 4). Veja: [capítulo 9](09-malhas.md).

## Backends (E3xxx)

### E3001 — amplitude inspection on a physical device

A leitura de amplitudes (efeito O) só está disponível em simuladores.

Reservado: a implementação de referência ainda não emite este código.

Origem no manuscrito: §6.2. Veja: [capítulo 8](08-propriedade-linear-e-efeitos.md).

### E3002 — type not supported by the backend

O backend rejeita o tipo em vez de convertê-lo em silêncio.

Reservado: a implementação de referência ainda não emite este código.

Origem no manuscrito: §6.2.

## Implantações e Contratos de Síntese (E4xxx, W4xxx)

### E4001 — hard constraint violated

O plano candidato viola comprovadamente uma restrição `require` do Contrato de Síntese.

Origem no manuscrito: §6.2. Veja: [capítulo 10](10-implantacoes-e-contratos.md), [capítulo 11](11-resultados-de-sintese.md).

### W4002 — hard constraint not verifiable

Uma restrição `require` não pode ser verificada (dados ausentes ou prova pendente). O resultado é inconclusivo e não é aceito como plano verificado.

Origem no manuscrito: §6.2. Veja: [capítulo 10](10-implantacoes-e-contratos.md), [capítulo 11](11-resultados-de-sintese.md), [capítulo 12](12-verificador.md).

### E4003 — invalid placement

`place` nomeia um rótulo de porta desconhecido, um índice inválido, um sítio fora da malha, ou dois rótulos no mesmo sítio.

Origem no manuscrito: §6.2. Veja: [capítulo 10](10-implantacoes-e-contratos.md).

### E4004 — unknown contract metric

`require` ou `prefer` referem-se a uma métrica que o compilador não define.

Origem no manuscrito: §7.2 (rev. 4). Veja: [capítulo 10](10-implantacoes-e-contratos.md).

### E4005 — deploy target not found

`deploy` nomeia um módulo ou uma malha não declarados, ou os argumentos genéricos não coincidem.

Origem no manuscrito: §7.2 (rev. 4). Veja: [capítulo 10](10-implantacoes-e-contratos.md).

### E4006 — no plan found

Nenhum candidato do espaço de busca explorado satisfaz as restrições obrigatórias. Uma busca heurística não prova inviabilidade; a mensagem diz o que foi explorado.

Origem no manuscrito: §7.2 (rev. 4). Veja: [capítulo 10](10-implantacoes-e-contratos.md), [capítulo 11](11-resultados-de-sintese.md).

## Especificação

- Manuscrito, [§6.2 Propriedade linear](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md#62-propriedade-linear): tabela original de diagnósticos e códigos acrescentados na revisão 4.
