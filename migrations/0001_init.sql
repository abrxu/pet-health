CREATE TABLE clinics (
    id uuid PRIMARY KEY,
    name text NOT NULL
);

CREATE TABLE users (
    id uuid PRIMARY KEY,
    email text NOT NULL UNIQUE,
    name text NOT NULL,
    role text NOT NULL CHECK (role IN ('vet', 'tutor')),
    password_hash text NOT NULL
);

CREATE TABLE clinic_memberships (
    clinic_id uuid REFERENCES clinics,
    user_id uuid REFERENCES users,
    PRIMARY KEY (clinic_id, user_id)
);

CREATE TABLE clinic_tutors (
    clinic_id uuid REFERENCES clinics,
    tutor_id uuid REFERENCES users,
    PRIMARY KEY (clinic_id, tutor_id)
);

CREATE TABLE sessions (
    token_hash bytea PRIMARY KEY,
    user_id uuid NOT NULL REFERENCES users ON DELETE CASCADE,
    active_clinic_id uuid,
    expires_at timestamptz NOT NULL,
    FOREIGN KEY (active_clinic_id, user_id) REFERENCES clinic_memberships ON DELETE CASCADE
);

CREATE TABLE pets (
    id uuid PRIMARY KEY,
    clinic_id uuid NOT NULL,
    tutor_id uuid NOT NULL,
    name text NOT NULL,
    FOREIGN KEY (clinic_id, tutor_id) REFERENCES clinic_tutors,
    UNIQUE (id, clinic_id, tutor_id)
);

CREATE TABLE consultations (
    id uuid PRIMARY KEY,
    clinic_id uuid NOT NULL,
    author_id uuid NOT NULL,
    consent boolean NOT NULL,
    consent_at timestamptz NOT NULL DEFAULT now(),
    notice_version text NOT NULL,
    upload_hash bytea,
    upload_expires_at timestamptz,
    original_text text,
    suggested_name text,
    reviewed_text text,
    pet_name text,
    revision integer NOT NULL DEFAULT 0,
    FOREIGN KEY (clinic_id, author_id) REFERENCES clinic_memberships,
    UNIQUE (id, clinic_id)
);

CREATE TABLE consultation_audio (
    consultation_id uuid PRIMARY KEY REFERENCES consultations ON DELETE CASCADE,
    mime text NOT NULL,
    payload bytea NOT NULL CHECK (octet_length(payload) BETWEEN 1 AND 100000000)
);

CREATE TABLE transcription_jobs (
    consultation_id uuid PRIMARY KEY REFERENCES consultation_audio ON DELETE CASCADE,
    state text NOT NULL DEFAULT 'queued' CHECK (state IN ('queued', 'processing', 'failed', 'ready')),
    updated_at timestamptz NOT NULL DEFAULT now(),
    attempts integer NOT NULL DEFAULT 0,
    lease_token uuid,
    lease_until timestamptz,
    CHECK ((state = 'processing') = (lease_token IS NOT NULL AND lease_until IS NOT NULL))
);
CREATE INDEX transcription_queue ON transcription_jobs (updated_at) WHERE state IN ('queued', 'processing');

CREATE TABLE consultation_shares (
    id uuid PRIMARY KEY,
    consultation_id uuid NOT NULL,
    clinic_id uuid NOT NULL,
    tutor_id uuid NOT NULL,
    pet_id uuid NOT NULL,
    pet_name text NOT NULL,
    reviewed_text text NOT NULL,
    revision integer NOT NULL,
    shared_at timestamptz NOT NULL DEFAULT now(),
    FOREIGN KEY (consultation_id, clinic_id) REFERENCES consultations (id, clinic_id) ON DELETE CASCADE,
    FOREIGN KEY (pet_id, clinic_id, tutor_id) REFERENCES pets (id, clinic_id, tutor_id),
    UNIQUE (consultation_id, tutor_id)
);
CREATE INDEX tutor_history ON consultation_shares (tutor_id, shared_at DESC);

CREATE TABLE invitations (
    token_hash bytea PRIMARY KEY,
    share_id uuid NOT NULL REFERENCES consultation_shares ON DELETE CASCADE,
    expires_at timestamptz NOT NULL,
    used_at timestamptz
);
