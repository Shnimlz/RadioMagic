-- Keys are full vehicle script IDs (e.g. "Base.ModernCar", "Base.92nissanGTR").
-- Values can be a preset string ("Radio", "Tape", "Stereo", "Bass", "Clean")
-- or a partial acoustic table:
--   { preset="Bass", gain=1.08, seal=1.05, bleed=0.76, glass=0.82, door=0.68, range=1.15, openTop=false }
RadioMagicOverrides = RadioMagicOverrides or {}
-- RadioMagicOverrides["Base.MyCar"] = "Bass"
-- RadioMagicOverrides["Base.ModernCar"] = { preset = "Bass", gain = 1.06, range = 1.12 }
