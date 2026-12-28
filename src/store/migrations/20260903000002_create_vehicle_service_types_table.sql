-- Mirrors Go migration 20260903000002_create_vehicle_service_types_table.
CREATE TABLE vehicle_service_types (
    id TEXT NOT NULL PRIMARY KEY,
    icon TEXT NOT NULL,
    label TEXT NOT NULL
);
