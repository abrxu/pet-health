# pethealth.ai

Scribe veterinário em português para consultas simuladas de cães e gatos. A clínica registra a decisão do tutor, grava e revisa o atendimento. O tutor consulta o texto que o veterinário compartilhou com a conta dele.

## Rodar a demonstração

Pré-requisitos: Rust estável, Docker Compose para o PostgreSQL e Chrome para testar a gravação e a instalação. Rode na raiz do repositório:

```sh
cp .env.example .env
docker compose up -d --wait postgres
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
./scripts/build-web.sh
cargo run --locked -p pethealth-web -- seed-demo
```

Abra dois terminais na raiz e rode um processo em cada um:

```sh
cargo run --locked -p pethealth-web
cargo run --locked -p pethealth-worker
```

Abra [pethealth.ai em localhost](http://localhost:3000). A senha dos quatro usuários de demonstração é `pethealth-demo`.

| Perfil | E-mail | Clínica |
| --- | --- | --- |
| Dra. Marina Costa | `vet@demo.test` | Patas & Afeto |
| Dr. Rafael Dias | `vet2@demo.test` | Horizonte |
| Camila Almeida | `tutor@demo.test` | Patas & Afeto |
| Lucas Martins | `tutor2@demo.test` | Patas & Afeto e Horizonte |

1. Entre como Marina, abra **Nova consulta** e apresente o aviso. Ao autorizar, escolha **Simular nome claro** ou carregue `fixtures/nome-claro.mp3`. Envie o áudio para transcrição. A opção **Continuar sem gravação** encerra esse percurso e registra a recusa.
2. Confirme **Luna**, revise o texto, salve e escolha **Camila Almeida**. Revise e confirme o compartilhamento. Copie o link exibido.
3. Abra o link em outro perfil de navegador e entre como Camila. O botão do convite abre a consulta. Ela também aparece no histórico em [Área do tutor](http://localhost:3000/tutor/).
4. Entre como Lucas em um terceiro perfil e tente o mesmo convite e a URL do atendimento. O acesso deve ser negado. Faça o mesmo como Rafael na URL da área veterinária para conferir o isolamento da clínica.
5. Repita com **Simular nome ambíguo**. Preencha **Nina** manualmente. Para repetir a mesma consulta fictícia com histórico contínuo, selecione o pet existente no momento de compartilhar.
6. No Chrome, abra `/tutor/` e instale **pethealth.ai · Área do tutor** pelo menu do navegador. Abra a PWA, confira o histórico e repita com o navegador offline.

O backend `demo` retorna os textos sintéticos associados aos dois MP3s do repositório. Defina `DEMO_FAIL_FIRST=true` no ambiente do worker para simular a primeira falha do arquivo de nome claro em cada consulta. Clique em **Tentar novamente** para usar o áudio que já foi recebido.

## Transcrição com a OpenAI

Use apenas áudio simulado durante a demonstração, inclusive ao testar o microfone. Defina a chave `OPENAI_API_KEY` no ambiente privado do worker e selecione `TRANSCRIPTION_BACKEND=openai`. O worker usa `OPENAI_TRANSCRIPTION_MODEL=gpt-transcribe` por padrão e envia o arquivo com `language=pt`. Grave com **Iniciar gravação**, use **Pausar** e **Retomar** e encerre com **Encerrar e transcrever**. Com o transcritor de demonstração, use os MP3s fornecidos para obter uma transcrição.

Para arquivos acima de 25 MB, instale `ffmpeg` no PATH do worker. A API recebe até 100 MB. O worker converte áudios grandes em segmentos MP3, valida os tamanhos e junta o texto na ordem do áudio. Cada tentativa guarda o áudio original no PostgreSQL e mantém o rascunho separado da versão revisada. [Documentação de transcrição da OpenAI](https://developers.openai.com/api/docs/guides/speech-to-text)

## Arquitetura

- `crates/web` contém o servidor Axum e as interfaces Leptos CSR em WebAssembly. Axum serve as duas áreas, o manifesto e a API na mesma origem. Configure `APP_ORIGIN` com a origem pública exata, use HTTPS e habilite `COOKIE_SECURE=true` fora do localhost.
- `crates/worker` consome uma fila PostgreSQL entre processos. Cada consulta tem um job, com reserva renovável e retomada após expiração. Os erros de processamento liberam uma nova tentativa com o mesmo áudio.
- O servidor usa sessões em cookies identificadas por tokens aleatórios armazenados como hash, vínculo clínico nos acessos veterinários e concessão explícita à conta do tutor. Os convites expiram em 48 horas e estão vinculados à conta destinatária. Compartilhar materializa uma cópia da revisão, que só muda quando o veterinário compartilha de novo.
- O áudio fica em uma tabela privada do PostgreSQL e é gravado por uma URL temporária de uso único vinculada à sessão veterinária. As respostas da API usam `Cache-Control: no-store`. A PWA consulta o servidor em rede e mostra uma tela de reconexão quando offline.

As rotas de API também estão disponíveis sob `/api`. Para chamadas que alteram o estado, envie `X-Pethealth-Request: 1`. Uploads usam `PUT` para a URL retornada e levam o arquivo como corpo da requisição com o MIME correspondente.

## Verificações locais

```sh
cargo fmt --all -- --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo clippy --locked -p pethealth-web --lib --target wasm32-unknown-unknown -- -D warnings
cargo test --locked --workspace
cargo test --locked -p pethealth-worker -- --ignored
DEMO_FAIL_FIRST=true cargo run --locked -p pethealth-worker
```

Com a API e o worker de demonstração rodando, execute `python3 scripts/check-demo.py` para verificar os dois perfis veterinários, os dois tutores, a recusa, a recuperação da fila, os convites e a leitura da versão compartilhada. O script cria registros fictícios no banco configurado.

A página de privacidade é específica da demo. Antes de usar gravações reais, defina com a clínica a identificação do controlador, o tratamento pela OpenAI, os prazos, a rotina de exclusão e o canal para revogação e direitos. A base local retém os registros até que o operador limpe o banco. [LGPD, arts. 8º e 9º](https://planalto.gov.br/ccivil_03/_ato2015-2018/2018/lei/l13709compilado.htm)

Veja [o roteiro de entrevistas e avaliação](docs/descoberta.md).
