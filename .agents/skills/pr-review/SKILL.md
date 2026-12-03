---
name: pr-review
description: "Revisa diffs e pull requests GitHub com evidências verificáveis, comentários inline acionáveis, pontos bloqueantes e não bloqueantes e revalidação após alterações. Use em autorrevisão e em revisão de terceiros."
---

# Revisão de PR

Leia a descrição, a especificação disponível, o diff e o código relacionado na base e na revisão proposta. Inspecione os checks existentes e as conversas abertas. Confirme o SHA revisado. Avalie correção, casos de borda, compatibilidade, segurança defensiva, testes e manutenibilidade nas superfícies apontadas pelo blast radius. Revise o caminho normal, dados já existentes e, quando relevante, falha parcial, repetição e concorrência.

Use a IA para levantar hipóteses. Verifique cada achado no fluxo de código, em contratos, em resultados de análise estática ou em testes com dados seguros e representativos. Uma prova pelo fluxo de código pode bastar se as condições e a consequência forem demonstráveis. Uma hipótese baseada apenas na saída de um modelo fica como pergunta acionável ou é descartada. Para dúvidas materiais de prontidão, indique a evidência faltante no resumo.

## Comentários no GitHub

- **`[BLOQUEANTE]`** para problema verificado que precisa de resolução antes do merge, como regressão, violação de contrato, requisito obrigatório descumprido ou ausência comprovada de validação essencial. Diga qual condição aciona o problema, quem ou o que é afetado, a evidência e o resultado esperado para resolver.
- **`[NÃO BLOQUEANTE]`** para melhoria opcional com benefício concreto. Explique o ganho e proponha um próximo passo. Para hipótese material ainda em aberto, formule uma pergunta específica e indique o que pode verificá-la.
- Publique um comentário por problema na linha ou no menor trecho pertinente. Use o lado do diff que contém a linha e o SHA efetivamente revisado. Para um problema transversal ou sem linha disponível, use o resumo da review. Consolide ocorrências com a mesma causa e reutilize conversas existentes. Evite repetir check failures já visíveis, salvo quando a análise acrescentar causa, impacto ou ação.
- Quando autorizado a publicar em PR de terceiros, use `Request changes` para bloqueios confirmados se a conta e as regras permitirem. Use `Comment` para sugestões e dúvidas. Quando o usuário pedir uma avaliação sem autorizar postagem, devolva os comentários com arquivo e linha e um resumo no canal solicitado.
- Na autorrevisão, corrija os bloqueios no escopo e registre pendências no corpo do PR, com comentários nas linhas pertinentes quando autorizado e útil. A decisão de aprovação cabe a um revisor humano habilitado. Em nova rodada, confirme a revisão atual, confira se os problemas anteriores foram endereçados e atualize as conversas pertinentes com evidência.

No resumo, informe o SHA, a decisão de revisão, bloqueios ainda abertos, sugestões relevantes e limites de verificação. Se a revisão não encontrou bloqueios, informe o escopo verificado e quais checks continuam pendentes, se houver.
