# Estratégia de testes da integração CM

**Estado:** Proposta

## 1. Objectivo

Verificar que um componente CM reproduz o comportamento esperado, comunica correctamente com Rust e não introduz regressões no Coiman.

## 2. Testes de referência

A implementação em `crates/coiman-core/src/editor/find.rs` é a referência inicial para o piloto.

Os testes existentes cobrem:
- Pesquisa literal e regex.
- Sensibilidade a maiúsculas/minúsculas.
- Palavra completa.
- Offsets em caracteres com texto Unicode.
- Padrões inválidos.
- Limite de resultados de pesquisa.
- Substituição literal.
- Grupos de captura.
- Linhas CRLF.

Antes de implementar CM, rever os testes e identificar comportamentos que ainda não estejam cobertos.

## 3. Casos adicionais

Adicionar testes para:
- Texto vazio e query vazia.
- Limite zero e limites elevados.
- Caracteres multibyte antes, dentro e depois da correspondência.
- Combinações de Unicode e limites de palavra.
- Correspondências adjacentes.
- Correspondências vazias em regex.
- Grupos de captura inexistentes ou opcionais.
- Substituições com caracteres especiais.
- CRLF, LF e texto sem newline final.
- Mensagens JSON truncadas ou malformadas.
- Timeout e encerramento inesperado do processo.

## 4. Categorias de testes

### Unitários
Testam cada operação CM sem processo externo.

### Contrato
Confirmam que Rust e CM interpretam os mesmos pedidos e respostas.

### Integração
Iniciam o processo CM e executam pedidos reais.

### Regressão
Comparam resultados com a implementação Rust.

### Plataforma
Validam compilação e execução nos sistemas declarados como suportados.

### Desempenho
Medem arranque, latência, throughput, memória e custo de serialização.

## 5. Critérios de aceitação

Um piloto não passa apenas porque compila. Deve:
1. Passar todos os casos obrigatórios.
2. Ter diferenças documentadas.
3. Tratar erros de forma previsível.
4. Validar entradas e respostas.
5. Ser reproduzível.
6. Ter resultados de desempenho.
7. Ter instruções para executar os testes.

## 6. Integração contínua

A primeira fase deve manter os testes CM fora dos workflows obrigatórios do build principal. Depois da prova de conceito, pode ser criado um workflow dedicado.

A promoção para o build obrigatório exige:
- Toolchain CM fixada.
- Instalação reproduzível.
- Testes determinísticos.
- Suporte confirmado nas plataformas necessárias.
- Tempo de CI aceitável.

## 7. Relatório de resultados

Cada execução de benchmark deve registar:
- Commit do Coiman.
- Commit ou versão CM.
- Sistema operativo e arquitectura.
- Versões das toolchains.
- Comandos executados.
- Número de repetições.
- Resultados e dispersão.
- Limitações conhecidas.

## 8. Política de falhas

Uma falha de teste não deve ser ignorada para permitir a migração. Classificar a falha como bug, diferença de especificação, limitação da linguagem ou problema do ambiente. Registar a decisão e repetir os testes depois da correcção.
