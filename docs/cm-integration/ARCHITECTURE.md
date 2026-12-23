# Arquitectura proposta para a integração CM

**Estado:** Documento de desenho. As opções abaixo não estão aprovadas até serem registadas em [DECISIONS.md](DECISIONS.md).

## 1. Arquitectura actual relevante

O Coiman é um workspace Cargo. A arquitectura documentada separa:
- `crates/coiman-core`: modelo do editor e serviços sem dependências da interface gráfica.
- `crates/coiman-ide`: aplicação egui e integração das funcionalidades na interface.
- `crates/coiman-plugin`: ferramenta de publicação de plugins.
- `plugins/`: extensões WebAssembly desenvolvidas separadamente.

A integração CM deve respeitar esta separação. O primeiro piloto não deve introduzir dependências CM em `coiman-ide` nem alterar o sistema de plugins.

## 2. Limites de responsabilidade

**Rust**
- Mantém o ciclo de vida da aplicação.
- Controla a integração com o editor e os serviços do sistema.
- Valida pedidos e respostas.
- Decide quando executar ou desactivar um componente.

**CM**
- Implementa apenas a lógica atribuída ao componente experimental.
- Não acede directamente ao estado interno do IDE.
- Comunica através de um contrato explícito.

## 3. Opções de integração

| Opção | Benefício | Custo ou risco |
|---|---|---|
| Processo independente | Isolamento e substituição simples | Arranque, IPC e empacotamento |
| Biblioteca nativa | Menor custo de comunicação | ABI, memória e compatibilidade |
| C ABI | Interface conhecida entre linguagens | Camada adicional e regras de ownership |
| WebAssembly | Modelo de execução isolado | Integração com APIs e runtime |

A primeira prova deve comparar a opção de processo independente com os requisitos reais. Não escolher uma opção permanente sem medições.

## 4. Fluxo proposto para o piloto

1. O código Rust prepara um pedido.
2. O adaptador valida o pedido.
3. O processo CM recebe a mensagem.
4. O componente CM executa a operação.
5. O processo devolve uma resposta estruturada.
6. Rust valida a resposta e converte-a para os tipos internos.
7. Em caso de falha, Rust aplica o comportamento de erro definido.

## 5. Isolamento e falhas

O processo deve ter:
- Tempo limite configurável.
- Limite de tamanho de mensagem.
- Encerramento controlado.
- Tratamento de processo inexistente ou terminado.
- Mensagens de erro sem dados sensíveis desnecessários.
- Possibilidade de desactivar o componente.

Um processo separado não constitui, por si só, uma sandbox de segurança.

## 6. Memória e dados

Não partilhar ponteiros ou referências entre runtimes na primeira experiência. Os dados atravessam a fronteira através de mensagens serializadas.

Cada lado é responsável pela memória que cria.

## 7. Build e distribuição

O piloto deve compilar fora do workspace normal. Só depois de aprovação será definida a integração no Cargo, nos scripts e nos workflows.

A distribuição deve considerar cada plataforma suportada pelo Coiman. Não assumir que a disponibilidade do compilador CM ou do runtime é igual em Windows, Linux, macOS e Android.

## 8. Restrições do projecto

A integração não deve introduzir dependências de rede no workspace. Deve respeitar os controlos de dependências já existentes no projecto.

## 9. Questões por resolver

- Como localizar o compilador CM em cada plataforma?
- O runtime CM pode ser distribuído junto do Coiman?
- Qual é o custo de arranque do processo?
- Como gerir processos persistentes?
- Como versionar o protocolo?
- Que comportamento adoptar quando o componente falha?
- Como testar Android sem comprometer a distribuição actual?
