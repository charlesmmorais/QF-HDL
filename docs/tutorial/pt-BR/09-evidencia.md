# Lição 9 — Evidência e reprodutibilidade

[Índice](README.md) · Anterior: [Contratos de síntese](08-contratos.md) · Próxima: [Projeto de arquitetura](10-arquitetura.md)

**Objetivo:** gravar o resultado de uma compilação num arquivo de evidência, conferir sua integridade e reproduzi-lo a partir do código-fonte.

## O conceito

Um resultado científico precisa poder ser conferido por outra pessoa.
Para um compilador, isso significa responder a duas perguntas:

1. **Este arquivo é mesmo o que o compilador produziu?** (integridade)
2. **Se eu compilar a mesma fonte, obtenho o mesmo resultado?** (reprodutibilidade)

A QF-HDL responde com o **QFC** (manuscrito §7.3), um arquivo JSON que registra tudo o que a compilação decidiu e com base em quê: os hashes da fonte, da malha e da IR, a versão da ferramenta, o plano completo, os mapas inicial e final, as métricas, o rótulo de qualidade, as checagens do verificador e as opções usadas.
O nome lembra o *bitstream* de uma FPGA, a configuração gravada no chip, mas aqui se trata de uma configuração **virtual**.

O QFC é **selado**: o documento é posto em forma canônica (JCS, RFC 8785), e o SHA-256 dessa forma fica gravado no próprio arquivo.
Qualquer alteração, mesmo de um único dígito, muda o hash.

## Gravar a evidência

Sem `--no-qfc`, `qf build` grava o QFC ao lado da fonte:

```console
$ qf build contract.qfhdl
Bell@AdaptiveLine  optimal (two_qubit_gates = 1; gate-by-gate synthesis: each logical CX/CZ needs at least one native two-qubit gate)
  policy      swap+couplers
  placement   a→0  b→3
  metrics     qubits 2 · two-qubit gates 1 · depth 4 · latency 1.25 µs · reconfigurations 1
  strategies
    line 8   coupler         coupler 0<->3 switched on
  require     ✔ qubits <= 4   ✔ latency <= 2us
  explored    8 candidates (1 placement × 8 policies), exhaustive; Pareto set 2
  verifier    verified (12 independent checks)
  wrote       contract.qfc  sha-256 82afdb7ed9692461…
```

Abra `contract.qfc` num editor e procure as seções `plan`, `quality` e `verification`.
Os tempos aparecem em **picossegundos inteiros** (`1250000` = 1,25 µs): a QF-HDL evita números de ponto flutuante na evidência, para que o mesmo plano gere sempre os mesmos bytes, em qualquer máquina.

## Conferir a integridade

```console
$ qf verify contract.qfc
ok: contract.qfc is intact
  deploy      Bell@AdaptiveLine
  built by    qf-hdl 0.1.0
  verifier    verified
  sha-256     82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
```

## Reproduzir a partir da fonte

O QFC guarda o hash da fonte, não o texto dela.
Com a fonte em mãos, `--source` recompila tudo e exige um arquivo **idêntico byte a byte**:

```console
$ qf verify contract.qfc --source contract.qfhdl
reproduced: byte-identical QFC regenerated from the source
  recorded    82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
  regenerated 82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
```

Isso só é possível porque a compilação é **determinística**: a mesma fonte, com a mesma versão da ferramenta, produz o mesmo plano, na mesma ordem, com os mesmos números.

## Adulterar a evidência

Suponha que alguém edite o arquivo para anunciar um plano mais rápido.
Em `contract.qfc`, troque `"makespan": 1250000` por `"makespan": 1000000`:

<!-- edit: contract.qfc | "makespan": 1250000 | "makespan": 1000000 -->

```console fails
$ qf verify contract.qfc
error: QFC: hash mismatch: recorded 82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9, computed 4d9472b182b5a89513705f86c8ed617850fa12dacee2a90383f072cfa5eb276f
```

O hash gravado não confere com o conteúdo, e a alteração é detectada.
Desfaça a edição antes de continuar:

<!-- edit: contract.qfc | "makespan": 1000000 | "makespan": 1250000 -->

```console
$ qf verify contract.qfc
ok: contract.qfc is intact
  deploy      Bell@AdaptiveLine
  built by    qf-hdl 0.1.0
  verifier    verified
  sha-256     82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
```

> **Integridade não é autenticidade.** Quem edita o arquivo pode recalcular o hash.
> O hash prova que o arquivo está coerente consigo mesmo; para provar que ele saiu desta fonte, use `--source`, que refaz a compilação.

## Exercício

Mude a fonte, e não o QFC: em `contract.qfhdl`, troque `duration cx = 100ns;` por `duration cx = 90ns;`.
O QFC antigo ainda é reproduzido pela fonte nova?

<!-- edit: contract.qfhdl | duration cx = 100ns; | duration cx = 90ns; -->

<details>
<summary>Resposta</summary>

Não. O arquivo está íntegro, mas descreve outra fonte:

```console fails
$ qf verify contract.qfc --source contract.qfhdl
not reproduced: the regenerated QFC differs
  the source differs from the one recorded
  sections that differ: fabric, plan, source, verification
  recorded    82afdb7ed9692461a982db4082e1fef4dff7dd9c481e8b12ee7317875e0e69d9
  regenerated afcc61ffbae95c9c75dc35ab1e89e03ed375c15a082d40445f454f15740b7164
```

A ferramenta diz quais seções mudaram: a malha (outra duração), o plano (outra latência), a fonte e a verificação.
Num artigo, publicar o QFC junto com a fonte permite que qualquer leitor faça esta mesma checagem.

</details>

## Resumo

- `qf build` grava um QFC selado com o plano, as métricas, a qualidade e a verificação.
- `qf verify ARQUIVO.qfc` confere a integridade; `--source` recompila e exige bytes idênticos.
- A compilação é determinística, e os tempos são inteiros em picossegundos.
- Integridade (hash) não é autenticidade: a prova forte é reproduzir a partir da fonte.
