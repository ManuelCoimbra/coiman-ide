# Estratégia de integração da CM no Coiman IDE

**Estado:** Proposta para revisão  
**Âmbito:** Integração experimental da CM no Coiman IDE

## 1. Contexto

O Coiman é um IDE organizado como workspace Cargo. A lógica que pode funcionar sem janela está em `coiman-core`; a aplicação gráfica está em `coiman-ide`. As extensões são desenvolvidas separadamente e utilizam WebAssembly.

A CM é uma linguagem independente, com compilador e ferramentas próprios. A sua utilização no Coiman deve ser validada com componentes reais e isolados.

## 2. Objectivos

- Testar a CM num projecto de dimensão real.
- Identificar limitações do compilador, runtime e biblioteca padrão.
- Medir o custo de compilação, execução, memória e distribuição.
- Preservar a estabilidade e a arquitectura do Coiman.
- Permitir que colaboradores continuem a contribuir em Rust.
- Manter os dois repositórios e os seus ciclos de lançamento independentes.

## 3. Fora do âmbito inicial

A primeira fase não pretende reescrever o IDE, substituir Rust, migrar a interface egui, alterar o sistema de extensões ou introduzir uma dependência CM no lançamento estável.

## 4. Princípios

1. **Integração gradual.** Cada componente é avaliado individualmente.
2. **Rust preservado.** A implementação original permanece disponível durante a experiência.
3. **Isolamento.** O código experimental não altera o build normal.
4. **Contratos explícitos.** A fronteira entre linguagens define entradas, saídas e erros.
5. **Medição.** As decisões de desempenho usam benchmarks reproduzíveis.
6. **Compatibilidade.** Uma migração não pode excluir plataformas suportadas sem aprovação.
7. **Comunidade.** Conhecer CM não é requisito para contribuir em áreas Rust.
8. **Reversibilidade.** Cada componente promovido tem um plano de recuperação.

## 5. Primeiro piloto proposto

O candidato inicial é o motor de pesquisa e substituição em `crates/coiman-core/src/editor/find.rs`.

A implementação Rust actual oferece pesquisa literal e por expressão regular, opções de maiúsculas/minúsculas e palavra completa, offsets em caracteres, limite de resultados para pesquisa e substituições com grupos de captura.

A experiência CM deve reproduzir o comportamento documentado pelos testes existentes. Antes de declarar equivalência, a equipa deve rever casos de Unicode, CRLF, limites, padrões inválidos, correspondências vazias e substituições.

## 6. Modelo de integração proposto

A primeira experiência deve avaliar um processo CM independente, com mensagens estruturadas. JSON é uma hipótese inicial, não uma decisão definitiva.

A arquitectura deve evitar que o Coiman dependa de detalhes internos do runtime CM.

## 7. Critérios para continuar

A experiência só avança quando:
- os resultados funcionais correspondem aos testes de referência;
- o comportamento em erros está definido;
- a comunicação é reproduzível;
- os custos de arranque e serialização são medidos;
- a compilação é compatível com as plataformas alvo;
- existe um responsável pela manutenção.

## 8. Critérios para parar ou recuar

Suspender a experiência se a CM não suportar requisitos essenciais, se a integração introduzir riscos desproporcionados, se a compatibilidade for insuficiente ou se não existir capacidade de manutenção.

## 9. Relação com os outros documentos

- O plano está em [EXECUTION_PLAN.md](EXECUTION_PLAN.md).
- As decisões estão em [DECISIONS.md](DECISIONS.md).
- A arquitectura está em [ARCHITECTURE.md](ARCHITECTURE.md).
- O protocolo está em [INTEGRATION_PROTOCOL.md](INTEGRATION_PROTOCOL.md).
- A validação está em [TESTING_STRATEGY.md](TESTING_STRATEGY.md).
