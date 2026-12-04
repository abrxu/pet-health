# Desenvolvimento e revisão no GitHub

## 🛠️ Desenvolvimento assistido por IA

1. Abra uma issue com o formulário **Desenvolvimento assistido por IA**. Descreva o comportamento atual, o resultado esperado e como verificar o aceite.
2. Passe o link da issue ao Codex com o repositório e a branch base. Use [AGENTS.md](../AGENTS.md) e a [skill de desenvolvimento](../.agents/skills/ai-development/SKILL.md) para orientar a implementação e os checks.
3. Revise o diff antes de publicar. Abra um PR com o [template padrão](pull_request_template.md), incluindo blast radius, evidência dos checks e o link da issue.

## 🚦 Qualidade no PR

- **Quality Gate** verifica o template, o score e o semáforo em PRs para `main`. Este é o check obrigatório. Editar a descrição ou enviar commits dispara nova validação.
- Para validar sob demanda, um colaborador com permissão de escrita pode publicar `/quality-gate` como comentário na conversa do PR. O bot lê a descrição atual e responde no próprio PR. O bot também publica pendências automaticamente e atualiza o mesmo comentário quando elas forem resolvidas.
- **AI Review** revisa o diff após o gate passar em PRs prontos de branches do próprio repositório. A IA publica sugestões e possíveis bloqueios. A decisão sobre bloqueios depende de evidência e revisão humana.
- **MVP Tests** executa regressões Rust, verifica os tipos da interface para WebAssembly e valida o roteiro HTTP com PostgreSQL, FFmpeg e áudios sintéticos. Veja a execução na aba **Checks** do PR.
- Faça o merge depois de resolver os bloqueios confirmados e obter os checks obrigatórios da revisão atual.
