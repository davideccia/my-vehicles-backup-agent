-- Mirrors Go migration 20260903000004_create_vehicle_services_table.
-- date is a LocalDate as epoch-day integer.
CREATE TABLE vehicle_services (
    id TEXT NOT NULL PRIMARY KEY,
    vehicle_id TEXT NOT NULL,
    vehicle_service_type_id TEXT NOT NULL,
    date INTEGER NOT NULL,
    amount REAL NOT NULL,
    place TEXT,
    notes TEXT,
    odometer INTEGER
);

CREATE INDEX vehicle_services_vehicle_id_index ON vehicle_services (vehicle_id);
CREATE INDEX vehicle_services_vehicle_service_type_id_index ON vehicle_services (vehicle_service_type_id);
CREATE INDEX vehicle_services_date_index ON vehicle_services (date);
