#!/usr/bin/env python3

from http.cookiejar import CookieJar
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import time
from urllib.error import HTTPError
from urllib.parse import urlsplit
from urllib.request import HTTPCookieProcessor, Request, build_opener

ORIGIN = os.environ.get("APP_ORIGIN", "http://localhost:3000")
ROOT = Path(__file__).resolve().parents[1]
NOTICE = "demo-pt-BR-v1"


class Client:
    def __init__(self):
        self.opener = build_opener(HTTPCookieProcessor(CookieJar()))

    def call(self, method, path, status=200, body=None, mime="application/json", origin=ORIGIN):
        headers = {"Origin": origin, "X-Pethealth-Request": "1"}
        if body is not None:
            headers["Content-Type"] = mime
            if not isinstance(body, bytes):
                body = json.dumps(body).encode()
        request = Request(ORIGIN + path, data=body, headers=headers, method=method)
        try:
            response = self.opener.open(request, timeout=10)
        except HTTPError as error:
            response = error
        with response:
            content = response.read()
            assert response.status == status, (method, path.split("/audio/")[0], response.status, status)
            if path.startswith("/api/"):
                assert response.headers["Cache-Control"] == "no-store"
            if content and response.headers.get_content_type() == "application/json":
                return json.loads(content)
            return content

    def login(self, email, role):
        profile = self.call("POST", "/api/session", body={"email": email, "password": "pethealth-demo"})
        assert profile["role"] == role
        return profile

    def create(self, authorized):
        return self.call("POST", "/api/consultations", 201, {"authorized": authorized, "notice_version": NOTICE})

    def wait(self, path, target):
        for _ in range(40):
            data = self.call("GET", path)
            if data["status"] == target:
                return data
            time.sleep(0.25)
        raise AssertionError((target, data["status"]))

    def upload(self, created, fixture):
        payload = (ROOT / "fixtures" / f"{fixture}.mp3").read_bytes()
        return self.call("PUT", created["upload_url"], 204, payload, "audio/mpeg")


def main():
    vet, vet2, tutor, tutor2, guest = (Client() for _ in range(5))
    guest.call("GET", "/api/tutor/consultations", 401)
    guest.call("GET", "/session", 401)
    clinic1 = vet.login("vet@demo.test", "vet")["clinic"]["id"]
    clinic2 = vet2.login("vet2@demo.test", "vet")["clinic"]["id"]
    assert clinic1 != clinic2
    vet.call("PUT", "/api/session/clinic", 404, {"clinic_id": clinic2})
    vet.call("POST", "/api/consultations", 403, {"authorized": True, "notice_version": NOTICE}, origin="https://example.test")
    tutor.login("tutor@demo.test", "tutor")
    tutor2.login("tutor2@demo.test", "tutor")

    refused = vet.create(False)
    assert refused["upload_url"] is None
    refusal = f"/api/consultations/{refused['id']}"
    assert vet.call("GET", refusal)["status"] == "refused"
    vet.call("POST", f"{refusal}/upload-url", 409)
    vet.call("POST", f"{refusal}/transcribe", 409)
    print("✓ sessão, clínica ativa e recusa de gravação")

    created = vet.create(True)
    path = f"/api/consultations/{created['id']}"
    vet.call("POST", f"{path}/transcribe", 409)
    vet2.call("GET", path, 404)
    vet2.call("POST", f"{path}/transcribe", 404)
    tutor.call("GET", path, 403)
    fake_upload = (ROOT / "fixtures/nome-claro.mp3").read_bytes()
    vet2.call("PUT", created["upload_url"], 404, fake_upload, "audio/mpeg")
    vet.upload(created, "nome-claro")
    vet.call("PUT", created["upload_url"], 404, fake_upload, "audio/mpeg")
    with ThreadPoolExecutor(max_workers=2) as executor:
        results = [executor.submit(vet.call, "POST", f"{path}/transcribe", 202) for _ in range(2)]
        for result in results:
            result.result()
    vet.wait(path, "failed")
    vet.call("POST", f"{path}/transcribe", 202)
    ready = vet.wait(path, "ready")
    assert ready["suggested_name"] == "Luna"
    vet2.call("PATCH", path, 404, {"pet_name": "Luna", "reviewed_text": "Inacessível", "revision": 0})
    print("✓ upload único, fila idempotente, isolamento entre clínicas e retry sem reenviar")

    ambiguous = vet.create(True)
    ambiguous_path = f"/api/consultations/{ambiguous['id']}"
    vet.upload(ambiguous, "nome-ambiguo")
    vet.call("POST", f"{ambiguous_path}/transcribe", 202)
    assert vet.wait(ambiguous_path, "ready")["suggested_name"] is None
    vet.call("PATCH", ambiguous_path, 400, {"pet_name": "", "reviewed_text": "Texto", "revision": 0})
    manual = vet.call("PATCH", ambiguous_path, body={"pet_name": "Nina", "reviewed_text": "Consulta fictícia da Nina.", "revision": 0})
    assert manual["pet_name"] == "Nina"
    print("✓ sugestões clara e ambígua e confirmação manual")

    recipients = vet.call("GET", "/api/recipients")
    recipient = next(person for person in recipients if person["email"] == "tutor@demo.test")
    assert any(person["email"] == "tutor2@demo.test" for person in recipients)
    assert recipient["id"] not in {person["id"] for person in vet2.call("GET", "/api/recipients")}
    shared_request = {"tutor_id": recipient["id"], "pet_id": None, "pet_name": "Luna", "revision": 0}
    vet.call("POST", f"{path}/shares", 409, shared_request)
    history_before_review = {row["id"] for row in tutor.call("GET", "/api/tutor/consultations")}
    vet.call("PATCH", path, body={"pet_name": "Luna", "reviewed_text": "Revisão autorizada da Luna.", "revision": 0})
    history_after_review = {row["id"] for row in tutor.call("GET", "/api/tutor/consultations")}
    assert history_after_review == history_before_review
    vet.call("POST", f"{path}/shares", 409, shared_request)
    shared_request["revision"] = 1
    vet2.call("POST", f"{path}/shares", 404, shared_request)
    invitation = vet.call("POST", f"{path}/shares", 201, shared_request)
    token = urlsplit(invitation["invite_url"]).fragment
    tutor2.call("POST", "/api/tutor/invitations", 404, {"token": token})
    share_id = tutor.call("POST", "/api/tutor/invitations", 200, {"token": token})["share_id"]
    tutor.call("POST", "/api/tutor/invitations", 404, {"token": token})
    direct = f"/api/tutor/consultations/{share_id}"
    assert any(row["id"] == share_id for row in tutor.call("GET", "/api/tutor/consultations"))
    assert not any(row["id"] == share_id for row in tutor2.call("GET", "/api/tutor/consultations"))
    tutor2.call("GET", direct, 404)
    guest.call("GET", direct, 401)
    assert tutor.call("GET", direct)["reviewed_text"] == "Revisão autorizada da Luna."
    vet.call("PATCH", path, body={"pet_name": "Luna", "reviewed_text": "Rascunho de nova revisão.", "revision": 1})
    assert tutor.call("GET", direct)["reviewed_text"] == "Revisão autorizada da Luna."
    vet.call("POST", f"{path}/transcribe", 409)
    shared_request["revision"] = 2
    vet.call("POST", f"{path}/shares", 201, shared_request)
    assert tutor.call("GET", direct)["reviewed_text"] == "Rascunho de nova revisão."
    tutor.call("DELETE", "/api/session", 204, {})
    tutor.call("GET", direct, 401)
    print("✓ revisão, versão publicada, convite de uso único, dois tutores e acesso por ID direto")


if __name__ == "__main__":
    main()
