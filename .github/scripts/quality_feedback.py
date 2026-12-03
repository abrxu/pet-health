import json
import os
import subprocess
from pathlib import Path
from urllib.parse import quote, urlencode

from quality_gate import validate_description

COMMENT_TITLE = "### 🚦 Quality Gate"
BOT_LOGIN = "github-actions[bot]"


def github(path, *, method=None, payload=None, paginate=False):
    repo = os.environ["GITHUB_REPOSITORY"]
    command = ["gh", "api", f"repos/{repo}{path}"]
    if method:
        command += ["--method", method, "--input", "-"]
    if paginate:
        command += ["--paginate", "--slurp"]
    result = subprocess.run(
        command,
        input=json.dumps(payload) if payload is not None else None,
        capture_output=True,
        text=True,
    )
    if result.returncode:
        raise RuntimeError(f"Falha na API do GitHub ({method or 'GET'}).")
    response = json.loads(result.stdout)
    return [item for page in response for item in page] if paginate else response


def eligible_pr(pull_request):
    return pull_request["state"] == "open" and pull_request["base"]["ref"] == "main"


def command_pr(event):
    comment = event["comment"]
    if comment["body"] != "/quality-gate" or comment["user"]["type"] != "User":
        return None
    login = quote(comment["user"]["login"], safe="")
    access = github(f"/collaborators/{login}/permission")
    if access["permission"] not in {"admin", "maintain", "write"}:
        return None
    return github(f"/pulls/{event['issue']['number']}")


def completed_run_pr(run):
    if run["path"].split("@", 1)[0] != ".github/workflows/quality-gate.yml":
        return None
    candidates = [github(f"/pulls/{item['number']}") for item in run["pull_requests"]]
    if not candidates and run.get("head_repository"):
        owner = run["head_repository"]["owner"]["login"]
        query = urlencode({"state": "open", "base": "main", "head": f"{owner}:{run['head_branch']}"})
        candidates = github(f"/pulls?{query}")

    matches = [
        candidate for candidate in candidates
        if eligible_pr(candidate) and candidate["head"]["sha"] == run["head_sha"]
    ]
    return matches[0] if len(matches) == 1 else None


def publish_feedback(pull_request, *, requested):
    number = pull_request["number"]
    errors = validate_description(pull_request.get("body"))
    comments_path = f"/issues/{number}/comments"
    existing = next(
        (
            comment for comment in github(f"{comments_path}?per_page=100", paginate=True)
            if (comment.get("user") or {}).get("login") == BOT_LOGIN
            and comment["body"].startswith(COMMENT_TITLE + "\n")
        ),
        None,
    )
    if not errors and not requested and existing is None:
        return

    latest = github(f"/pulls/{number}")
    if (
        not eligible_pr(latest)
        or latest["head"]["sha"] != pull_request["head"]["sha"]
        or latest.get("body") != pull_request.get("body")
    ):
        print("Descrição ou commit mudou durante a validação.")
        return

    result = (
        "❌ **Ajustes na descrição**\n\n" + "\n".join(f"- {error}" for error in errors)
        if errors else "✅ **Descrição e blast radius válidos.**"
    )
    body = f"{COMMENT_TITLE}\n\n{result}"
    if existing is not None and existing["body"] == body:
        return
    if existing is not None:
        github(f"/issues/comments/{existing['id']}", method="PATCH", payload={"body": body})
    else:
        github(comments_path, method="POST", payload={"body": body})


def main():
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text())
    requested = os.environ["GITHUB_EVENT_NAME"] == "issue_comment"
    pull_request = command_pr(event) if requested else completed_run_pr(event["workflow_run"])
    if pull_request and eligible_pr(pull_request):
        publish_feedback(pull_request, requested=requested)


if __name__ == "__main__":
    try:
        main()
    except RuntimeError as error:
        raise SystemExit(str(error)) from None
