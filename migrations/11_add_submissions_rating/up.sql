ALTER TABLE submissions ADD COLUMN rating INT NOT NULL DEFAULT (0);
CREATE TYPE submission_rate AS ENUM ('down', 'up');
CREATE TABLE user_submission_rate (
    submission_id INT NOT NULL REFERENCES submissions (id) ON DELETE CASCADE,
    user_id BIGINT NOT NULL REFERENCES users (id) ON DELETE CASCADE,
    rate submission_rate,

    PRIMARY KEY (submission_id, user_id)
);