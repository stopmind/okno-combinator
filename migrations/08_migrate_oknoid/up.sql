CREATE TABLE users
(
    id         BIGINT PRIMARY KEY,
    username   TEXT,
    firstname  TEXT NOT NULL,
    reputation INT NOT NULL DEFAULT 0,
    bio        TEXT,
    banned     BOOL NOT NULL DEFAULT FALSE
);

CREATE TABLE users_roles
(
    user_id BIGINT NOT NULL
        REFERENCES users (id) ON DELETE CASCADE,
    role INT NOT NULL,
    PRIMARY KEY (user_id, role)
);

CREATE TABLE notifications (
    id INT PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id BIGINT NOT NULL
       REFERENCES users (id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    body TEXT NOT NULL,
    seen BOOLEAN NOT NULL DEFAULT (false)
);

ALTER TABLE submissions ADD FOREIGN KEY (user_id) REFERENCES users (id) ON DELETE CASCADE;