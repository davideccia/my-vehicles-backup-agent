-- TEXT ids with varchar(36) semantics; no foreign keys.
CREATE TABLE vehicles (
    id TEXT NOT NULL PRIMARY KEY,
    plate_number TEXT NOT NULL,
    brand TEXT NOT NULL,
    model TEXT NOT NULL,
    year INTEGER NOT NULL,
    fuel_type TEXT NOT NULL,
    fuel_unit TEXT NOT NULL,
    purchase_date INTEGER,
    purchase_odometer INTEGER,
    color TEXT NOT NULL DEFAULT '#4CAF50'
);

CREATE UNIQUE INDEX vehicles_plate_number_unique ON vehicles (plate_number);
