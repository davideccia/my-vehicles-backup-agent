-- Schema v7: time-based cadence for service reminders.
--
-- `every` is an interval in KM only (the "km or days" comment in 000005 was
-- wrong: v6 clients only ever stored km) and becomes nullable. A reminder
-- now has `every` and/or the `interval_value` + `interval_unit` pair
-- (DAYS | MONTHS | YEARS); `created_at` is a LocalDate as epoch-day integer.
-- These invariants are enforced by request validation, not by SQL CHECKs.
--
-- SQLite cannot drop NOT NULL in place, so the table is rebuilt. Existing v6
-- rows keep `every`; the new columns start as NULL.
CREATE TABLE vehicle_service_reminders_new (
    id TEXT NOT NULL PRIMARY KEY,
    vehicle_id TEXT NOT NULL,
    vehicle_service_type_id TEXT NOT NULL,
    every INTEGER,
    interval_value INTEGER,
    interval_unit TEXT,
    created_at INTEGER
);

INSERT INTO vehicle_service_reminders_new (id, vehicle_id, vehicle_service_type_id, every)
SELECT id, vehicle_id, vehicle_service_type_id, every FROM vehicle_service_reminders;

DROP TABLE vehicle_service_reminders;

ALTER TABLE vehicle_service_reminders_new RENAME TO vehicle_service_reminders;

CREATE INDEX vehicle_service_reminders_vehicle_id_index ON vehicle_service_reminders (vehicle_id);
CREATE INDEX vehicle_service_reminders_vehicle_service_type_id_index ON vehicle_service_reminders (vehicle_service_type_id);
