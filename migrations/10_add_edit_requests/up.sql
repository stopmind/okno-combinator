CREATE TYPE edit_field AS ENUM ('bio', 'site');
CREATE TABLE edit_requests (
    id INT PRIMARY KEY GENERATED ALWAYS AS IDENTITY,
    user_id BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    field edit_field NOT NULL,
    value TEXT
)