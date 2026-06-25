# ToyDB

A PostgreSQL-compatible database built from scratch in Rust for learning purposes.

## What Works (Phase 1)

- **Wire Protocol**: PostgreSQL frontend/backend protocol — connect with `psql`
- **SQL Parser**: Hand-written lexer + recursive descent parser
- **Storage**: In-memory heap storage
- **Query Executor**: Volcano-style iterator model

### Supported SQL

```sql
CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT NOT NULL, active BOOLEAN);
INSERT INTO users VALUES (1, 'alice', true);
INSERT INTO users (name, id) VALUES ('bob', 2);
SELECT * FROM users WHERE id > 0 AND active = true;
UPDATE users SET name = 'charlie' WHERE id = 1;
DELETE FROM users WHERE active = false;
DROP TABLE users;
```

## Running

```bash
cargo run
```

Connect with psql:
```bash
psql -h 127.0.0.1 -p 5433 -U test
```

## Testing

```bash
cargo test
```

## Architecture

```
psql ──TCP──► Wire Protocol ──► SQL Parser ──► Executor
                                                  │
                                            Catalog + Storage
```

## Roadmap

- [ ] Phase 2: Disk-based storage (8KB pages, buffer pool, heap files)
- [ ] Phase 3: B-tree indexes
- [ ] Phase 4: Transactions (BEGIN/COMMIT/ROLLBACK, locking)
- [ ] Phase 5: Write-ahead log (crash recovery)
- [ ] Phase 6: ORDER BY, JOINs, aggregates, MVCC
