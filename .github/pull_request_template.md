## 🎯 Objetivo da mudança

O que muda para o usuário, para quem integra com o sistema ou para quem opera o serviço? Qual comportamento precisa ser demonstrado para aceitar o PR?

## 💡 Por que esta mudança?

Que problema, requisito ou oportunidade motivou o PR? Qual evidência sustenta a decisão? Vincule a issue, o incidente, a especificação ou os dados relevantes.

## 🚦 Blast radius

- **Semáforo** — 🟢 Baixo · 🟡 Médio · 🔴 Alto · ⚪ Indeterminado
- **Score** — __/100
- **Agravante confirmado** — Informe Sim ou Não para risco comprovado de perda de dados ou quebra de autorização.

Use 0 para sem impacto, 10 para impacto delimitado e 20 para impacto amplo ou difícil de conter.

| Dimensão | Pontos | Quem ou o que pode ser afetado |
| --- | --- | --- |
| Alcance em usuários, serviços ou ambientes | | |
| Compatibilidade de APIs, eventos ou integrações | | |
| Dados, migrações ou estado persistente | | |
| Permissões e controles de acesso | | |
| Detecção, contenção e recuperação | | |

Faixas de score — 🟢 0–29 · 🟡 30–59 · 🔴 60–100. Se houver agravante confirmado, o score final é o maior entre a soma e 60. Se faltar evidência material e não houver agravante confirmado, use ⚪ Indeterminado, escreva — no score e nos pontos indeterminados e indique a evidência faltante.

## 🛡️ Riscos e mitigação

| O que pode dar errado | Como detectar | Como prevenir ou limitar | Como reverter ou recuperar |
| --- | --- | --- | --- |
| | | | |

Se houver rollout gradual, indique quem recebe a mudança primeiro e em que condições avançar, pausar ou reverter.

## 📊 Métricas e sinais de sucesso

Como vamos saber se a mudança funcionou? Que sinal indicaria uma regressão?

| Métrica ou sinal | Valor atual | Meta ou limite de alerta | Onde e quando medir |
| --- | --- | --- | --- |
| | | | |

Se não houver métrica aplicável, indique qual evidência vai demonstrar o resultado.

## 🧪 Verificações

- **Revisão validada** — SHA do commit.
- **Checks e testes** — Cenário, comando ou link e resultado.
- **Pendências** — O que ainda precisa ser validado e por quê.

## 💬 Revisão

- **Bloqueios abertos** — Vincule os comentários `[BLOQUEANTE]`, quando houver.
- **Sugestões** — Vincule os comentários `[NÃO BLOQUEANTE]` ou os itens de acompanhamento.
