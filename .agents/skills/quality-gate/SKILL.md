---
name: quality-gate
description: "Prepara, atualiza e verifica pull requests GitHub com template, análise de blast radius, checks reproduzíveis e critérios de prontidão. Use antes de abrir, atualizar ou marcar um PR como pronto."
---

# Quality gate de pull requests

1. Identifique o repositório, a branch base real, o escopo solicitado e a revisão proposta. Compare o diff completo desde o merge base e confira arquivos adicionados, removidos e renomeados. Antes de publicar, confirme que a branch remota contém exatamente os commits pretendidos. Preserve mudanças alheias e mantenha o PR focado no objetivo.
2. Avalie o blast radius seguindo dependências e contratos. Aponte consumidores diretos e indiretos, serviços, ambientes e grupos expostos. Verifique, quando aplicável, APIs ou eventos, dados antigos e migrações, permissões, configuração e infraestrutura. Descreva um modo concreto de falha, até onde pode se propagar, como detectá-lo e como limitar ou reverter o impacto. Identifique suposições sem evidência.
3. Descubra os comandos e checks existentes nos manifests, nos workflows, na documentação e nas regras do GitHub disponíveis. Rode as verificações reproduzíveis aplicáveis, como lint, tipos, build, testes ou análise estática, conforme a stack e o risco. Use dependências e ambiente fixados pelo projeto quando disponíveis. Registre comando ou link, resultado, escopo e SHA. Se houver falha aparentemente preexistente, compare com a base em ambiente equivalente antes de atribuí-la à base. Preserve o resultado de um check instável e registre a instabilidade. Uma nova execução verde isolada não comprova que o defeito foi corrigido.
4. Leia [pr-review](../pr-review/SKILL.md) e faça a autorrevisão usando o escopo solicitado, os contratos existentes e a evidência dos checks. Corrija bloqueios dentro do escopo e rode novamente as verificações afetadas. Registre bloqueios remanescentes e sugestões que merecem acompanhamento.
5. Preencha [.github/pull_request_template.md](../../../.github/pull_request_template.md) com os dados do diff. Em cada verificação, use `passou`, `falhou`, `pendente`, `não executado` ou `não aplicável`, com motivo nos três últimos casos. Um check configurado cujo estado não pôde ser consultado permanece sem evidência. Se o projeto ainda não tiver CI, declare isso e descreva as verificações locais que sustentam a mudança.
6. Ao publicar com autorização, procure PR aberto para a mesma origem e base antes de criar outro. Use o corpo preenchido explicitamente, por exemplo com `gh pr create --body-file`, e preserve o contexto manual ao atualizar o PR. Confirme a URL, as branches, o estado draft e o SHA publicado. Registre a evidência daquela revisão. Preserve os checks de integração que o GitHub avalia na revisão de merge ou na fila de merge, quando configurados.

## Blast radius

Pontue cada dimensão conforme o template e justifique com evidência. Use o semáforo correspondente ao total depois de aplicar o piso de 60 quando o agravante estiver confirmado. Para impacto material ainda sem evidência, registre a dimensão indeterminada e a verificação necessária.

- **Baixo** quando a mudança é localizada, reversível e tem consumidores bem delimitados. Alterações exclusivamente de documentação podem entrar aqui após conferir seu efeito no processo.
- **Médio** quando há dependências entre componentes ou efeito perceptível em fluxos ou grupos delimitados. Valide os consumidores afetados e explicite mitigação e rollback.
- **Alto** quando uma falha pode impactar muitos consumidores, comprometer autorização, causar perda de dados ou exigir recuperação complexa. Identifique responsáveis, validação de integração relevante e, quando houver deploy, estágio inicial, métricas, limites de interrupção e recuperação. Confirme a compatibilidade de versões e dados antes de supor que reverter o código recupera o sistema.
- **Indeterminado** quando faltam informações para delimitar um impacto material. Nomeie a lacuna, a evidência necessária e quem pode confirmá-la, quando conhecido.

## Prontidão

Mantenha ou abra o PR como draft enquanto houver bloqueio confirmado, check obrigatório sem êxito ou evidência essencial pendente. Para impacto alto ou indeterminado, identifique as lacunas que impedem avançar e procure os responsáveis pertinentes. Se o ambiente não permitir demonstrar um requisito essencial, mostre a validação pendente no corpo do PR. Ao atualizar o diff, revalide os resultados afetados e as aprovações exigidas pelo repositório. Se um check só for disparado quando o PR sair de draft, e esse for o único motivo para mantê-lo em draft, marque como pronto apenas quando a evidência disponível sustentar a revisão e o GitHub exigir esse check para merge. Registre a execução como pendente e mantenha o merge bloqueado até o resultado.

Consulte a [base de pesquisa](references/pesquisa.md) ao adaptar gates, regras de merge ou adoção de IA.
