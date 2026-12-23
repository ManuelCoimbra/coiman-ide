# Plano de execução da integração CM

**Estado:** Proposta  
**Regra:** Não iniciar uma etapa dependente antes de cumprir os critérios da etapa anterior.

## Etapa 0. Baseline do Coiman

**Objectivo:** Registar o comportamento e os custos actuais antes de introduzir CM.

Tarefas:
- Registar commit, versão, sistema operativo, arquitectura e toolchain.
- Medir compilação limpa e incremental.
- Medir testes do workspace.
- Registar tamanho dos artefactos e memória quando relevante.
- Identificar os testes actuais de pesquisa e substituição.

Entregáveis:
- Relatório de baseline.
- Comandos exactos utilizados.
- Ambiente e resultados registados.

Critério de saída: outra pessoa consegue repetir as medições.

## Etapa 1. Prova de comunicação

**Objectivo:** Validar o mecanismo de integração sem alterar o IDE.

Tarefas:
- Escolher uma versão CM estável e fixá-la para a experiência.
- Confirmar como compilar e executar o programa CM.
- Criar um processo mínimo de pedido/resposta.
- Definir erros, codificação e encerramento.
- Medir arranque e comunicação.

Entregáveis:
- Protótipo isolado.
- Contrato inicial.
- Testes de protocolo.

Critério de saída: processo Rust consegue enviar um pedido e interpretar uma resposta CM, incluindo erros.

## Etapa 2. Piloto cm-find

**Objectivo:** Reproduzir a funcionalidade de `find.rs` sem substituir Rust.

Tarefas:
- Criar `experiments/cm-find/`.
- Implementar as operações necessárias em CM.
- Reutilizar os casos de teste como especificação comportamental.
- Adicionar casos adicionais para limites e Unicode.
- Registar diferenças e limitações.

Critério de saída: todos os casos obrigatórios passam ou cada diferença está documentada e aceite como bloqueio conhecido.

## Etapa 3. Comparação

**Objectivo:** Comparar Rust e CM nas mesmas condições.

Métricas:
- Compilação limpa e incremental.
- Arranque do processo.
- Latência por pedido.
- Tempo de execução.
- Memória.
- Tamanho dos artefactos.
- Complexidade de manutenção.

Critério de saída: relatório reproduzível com conclusão e limitações.

## Etapa 4. Decisão sobre o piloto

Resultados possíveis:
- Aprovar a continuação.
- Corrigir limitações e repetir.
- Escolher outro mecanismo de integração.
- Suspender a experiência.

Não avançar automaticamente para outros componentes.

## Etapa 5. Componentes adicionais

Só após aprovação do piloto podem ser avaliados novos candidatos. EditorConfig é uma possibilidade, sujeita à revisão do código actual e à existência de testes de referência.

Cada novo componente exige uma ficha com âmbito, interfaces, testes, métricas, riscos e responsável.

## Etapa 6. Integração no build

Esta etapa só começa após decisão explícita. Inclui CI, empacotamento, compatibilidade por plataforma, documentação de instalação e plano de rollback.

## Etapa 7. Revisão

Rever decisões, riscos, custos e benefícios. A integração pode continuar, permanecer limitada a alguns componentes ou ser suspensa.

## Responsáveis

Os nomes ainda não estão atribuídos. Cada etapa deve indicar:
- Responsável técnico.
- Revisor.
- Responsável pelos testes.
- Pessoa que aprova a passagem de etapa.

## Regra de calendário

Os prazos são definidos depois da baseline e da confirmação de disponibilidade. Não usar estimativas como compromissos de lançamento.
