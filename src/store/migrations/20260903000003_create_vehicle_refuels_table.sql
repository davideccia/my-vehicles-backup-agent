-- Mirrors Go migration 20260903000003_create_vehicle_refuels_table.
-- date is a LocalDate as epoch-day integer; tank_status is 0-100%.
CREATE TABLE vehicle_refuels (
    id TEXT NOT NULL PRIMARY KEY,
    vehicle_id TEXT NOT NULL,
    date INTEGER NOT NULL,
    unit_price REAL NOT NULL,
    liters REAL NOT NULL,
    total_price REAL NOT NULL,
    tank_status INTEGER,
    place TEXT,
    odometer INTEGER
);

CREATE INDEX vehicle_refuels_vehicle_id_index ON vehicle_refuels (vehicle_id);
CREATE INDEX vehicle_refuels_date_index ON vehicle_refuels (date);
