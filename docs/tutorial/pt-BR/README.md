# Tutorial QF-HDL — do zero à arquitetura verificada

[English](../en/README.md) · [Índice geral](../README.md)

Esta trilha começa no primeiro qubit e termina com você comparando arquiteturas quânticas e lendo as evidências que o compilador produz para justificar cada decisão.
Cada lição é curta, traz um programa completo e mostra a saída real da ferramenta `qf`.

**Este tutorial é testado.** Todos os comandos abaixo são executados pela suíte de testes do projeto (`crates/qf-cli/tests/tutorial.rs`), e a saída mostrada no texto precisa ser idêntica à saída real.
Se a ferramenta mudar, o teste falha até o tutorial ser atualizado.

## Para quem é

- **Estudantes** de computação, física ou engenharia que já viram vetores e matrizes. Não é preciso saber mecânica quântica: os conceitos são introduzidos quando aparecem.
- **Pesquisadores e docentes** que queiram avaliar a linguagem. As lições 7 a 10 cobrem o que diferencia a QF-HDL: malhas, contratos de síntese e evidência reprodutível.

## A trilha

| # | Lição | Você vai aprender |
|---|---|---|
| 0 | [Preparação](00-preparacao.md) | Instalar `qf` e conferir a instalação. |
| 1 | [O primeiro qubit](01-primeiro-qubit.md) | Superposição, medição, `qf run`, sementes e probabilidades exatas. |
| 2 | [Emaranhamento](02-emaranhamento.md) | O par de Bell, `cx` e correlações. |
| 3 | [Qubits não se copiam nem se perdem](03-propriedade-linear.md) | Propriedade linear, `discard` e como ler um diagnóstico. |
| 4 | [Medição e realimentação](04-medicao-e-realimentacao.md) | Bits clássicos, vetores de bits e `if`. |
| 5 | [Unitários, adjuntos e módulos genéricos](05-unitarios-e-genericos.md) | `unitary`, `adjoint`, `for` e parâmetros como `N`. |
| 6 | [Teleporte](06-teleporte.md) | O protocolo completo como módulo reutilizável e por que a correção de fase importa. |
| 7 | [Malhas: o hardware entra em cena](07-malhas.md) | `fabric`, `deploy`, roteamento e o oráculo exato. |
| 8 | [Contratos de síntese](08-contratos.md) | `require`, `prefer`, reconfiguração e quando não existe plano. |
| 9 | [Evidência e reprodutibilidade](09-evidencia.md) | O arquivo QFC, verificação de integridade e reprodução a partir da fonte. |
| 10 | [Projeto de arquitetura](10-arquitetura.md) | Codesign de algoritmo e malha; exportar para OpenQASM 3. |

Reserve de 15 a 30 minutos por lição.
As lições 0 a 6 tratam da linguagem e da física; as lições 7 a 10, da compilação para hardware.

## Como estudar

Os programas ficam em [`docs/tutorial/programs/`](../programs/).
Abra um terminal nessa pasta e digite os comandos de cada lição: tudo o que aparece depois de `$` é o que você digita, e o restante é o que a ferramenta responde.
Os exercícios pedem pequenas alterações nos arquivos; se quiser recomeçar, restaure o arquivo com `git checkout -- docs/tutorial/programs`.

Para ir além do tutorial, consulte as regras exatas no [manual de referência](../../manual/pt-BR/README.md); a especificação normativa é o [manuscrito](../../spec/QF-HDL-v0.1-Manuscrito-de-Pesquisa.md).
As lições citam as seções correspondentes (por exemplo, §6.2).
