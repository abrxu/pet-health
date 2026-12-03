import json
import os
import re
from pathlib import Path

DIMENSIONS = (
    "Alcance em usuários, serviços ou ambientes",
    "Compatibilidade de APIs, eventos ou integrações",
    "Dados, migrações ou estado persistente",
    "Permissões e controles de acesso",
    "Detecção, contenção e recuperação",
)
REQUIRED_TEXT = {
    "🎯 Objetivo da mudança": ("O que muda para o usuário",),
    "💡 Por que esta mudança?": ("Que problema, requisito ou oportunidade",),
    "🛡️ Riscos e mitigação": ("Se houver rollout gradual",),
    "📊 Métricas e sinais de sucesso": (
        "Como vamos saber se a mudança funcionou?",
        "Se não houver métrica aplicável",
    ),
}
REQUIRED_FIELDS = {
    "🧪 Verificações": {
        "Revisão validada": "SHA do commit.",
        "Checks e testes": "Cenário, comando ou link e resultado.",
        "Pendências": "O que ainda precisa ser validado e por quê.",
    },
    "💬 Revisão": {
        "Bloqueios abertos": "Vincule os comentários",
        "Sugestões": "Vincule os comentários",
    },
}


def fields(section):
    return dict(re.findall(r"^(?:- )?\*\*([^\n]+?)\*\*[ \t]+—[ \t]*([^\n]*)", section, re.M))


def table_rows(section):
    return [
        [cell.strip() for cell in re.split(r"(?<!\\)\|", line[1:-1])]
        for line in section.splitlines()
        if line.startswith("|") and line.endswith("|")
    ]


def has_content(section, placeholders):
    prose = [
        line.strip()
        for line in section.splitlines()
        if line.strip() and not line.lstrip().startswith("|")
    ]
    rows = table_rows(section)
    return any(not line.startswith(placeholders) for line in prose) or any(
        len(row) == len(rows[0]) and all(row) for row in rows[2:]
    )


def validate_score(section):
    values = fields(section)
    rows = table_rows(section)[2:]
    if any(len(row) != 3 for row in rows) or sorted(row[0] for row in rows) != sorted(DIMENSIONS):
        return "Preencha as cinco dimensões da tabela de blast radius."

    points = {dimension: value for dimension, value, _ in rows}
    if any(not evidence or value not in {"0", "10", "20", "—"} for _, value, evidence in rows):
        return "Registre a evidência de cada dimensão e use pontos 0, 10, 20 ou —."

    aggravating = values.get("Agravante confirmado", "").strip().casefold()
    if aggravating not in {"sim", "não"}:
        return "Informe Sim ou Não no campo Agravante confirmado."

    light = values.get("Semáforo", "").strip()
    score = values.get("Score", "").strip()
    if "—" in points.values():
        if aggravating == "sim" or light != "⚪ Indeterminado" or score != "—":
            return "Com dimensão indeterminada, use ⚪ Indeterminado e score —, sem agravante confirmado."
        return None

    total = sum(map(int, points.values()))
    expected_score = max(total, 60) if aggravating == "sim" else total
    if score != f"{expected_score}/100":
        return f"Preencha o score como {expected_score}/100, conforme os pontos e o agravante."
    thresholds = ((60, "🔴 Alto"), (30, "🟡 Médio"), (0, "🟢 Baixo"))
    expected_light = next(light for minimum, light in thresholds if expected_score >= minimum)
    if light != expected_light:
        return f"Use {expected_light} para o score calculado."
    return None


def validate_description(body):
    body = (body or "").replace("\r\n", "\n")
    body = re.sub(r"<!--.*?-->|^[ \t]*```[^\n]*\n.*?^[ \t]*```[ \t]*$", "", body, flags=re.S | re.M)
    sections = dict(re.findall(r"^##[ \t]+([^\n]+)\n(.*?)(?=^##[ \t]+|\Z)", body, re.S | re.M))
    errors = [
        f"Preencha a seção {heading}."
        for heading, placeholders in REQUIRED_TEXT.items()
        if not has_content(sections.get(heading, ""), placeholders)
    ]
    for heading, required_fields in REQUIRED_FIELDS.items():
        values = fields(sections.get(heading, ""))
        for label, placeholder in required_fields.items():
            value = values.get(label, "").strip()
            if not value or value.startswith(placeholder):
                errors.append(f"Preencha {heading} / {label}.")

    score_error = validate_score(sections.get("🚦 Blast radius", ""))
    if score_error:
        errors.append(score_error)
    return errors


if __name__ == "__main__":
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    errors = validate_description(event["pull_request"].get("body"))
    for error in errors:
        print(f"::error::{error}")
    if errors:
        raise SystemExit(1)
    print("Template, evidências de blast radius, score e semáforo validados.")
