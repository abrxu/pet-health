# pethealth.ai

Scribe veterinário em português para consultas simuladas.

## Base local

```sh
cp .env.example .env
docker compose up -d --wait postgres
cargo run --locked -p pethealth-web -- seed-demo
cargo run --locked -p pethealth-web
```

Use `vet@demo.test`, `vet2@demo.test`, `tutor@demo.test` ou `tutor2@demo.test` com a senha `pethealth-demo`. As rotas da API aceitam o prefixo `/api` e alterações exigem o cabeçalho `X-Pethealth-Request: 1`.

Registre a autorização em `POST /consultations` antes de enviar o áudio à URL temporária. `POST /consultations/{id}/transcribe` exige upload concluído.

## Worker

Rode `cargo run --locked -p pethealth-worker` em outro terminal. Use os dois MP3s de `fixtures/` no modo demo. A configuração `TRANSCRIPTION_BACKEND=openai` exige `OPENAI_API_KEY`; o `ffmpeg` processa gravações acima de 25 MB.

O veterinário revisa o texto antes de compartilhar. O tutor consulta exclusivamente as versões que recebeu por concessão explícita.

## Área veterinária

Instale `rustup target add wasm32-unknown-unknown` e `cargo install wasm-bindgen-cli --version 0.2.130 --locked`, rode `./scripts/build-web.sh` e abra [localhost](http://localhost:3000). Use apenas áudio fictício.
