-- Mirrors Go migration 20260903000005_create_vehicle_service_reminders_table.
-- every is an interval in km or days.
CREATE TABLE vehicle_service_reminders (
    id TEXT NOT NULL PRIMARY KEY,
    vehicle_id TEXT NOT NULL,
    vehicle_service_type_id TEXT NOT NULL,
    every INTEGER NOT NULL
);

CREATE INDEX vehicle_service_reminders_vehicle_id_index ON vehicle_service_reminders (vehicle_id);
CREATE INDEX vehicle_service_reminders_vehicle_service_type_id_index ON vehicle_service_reminders (vehicle_service_type_id);
