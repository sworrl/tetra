#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoreTier {
    OfficialCanon,
    CommunitySubCanon,
    PostulatedGameLore,
}

impl LoreTier {
    pub const ALL: &'static [LoreTier] = &[
        LoreTier::OfficialCanon,
        LoreTier::CommunitySubCanon,
        LoreTier::PostulatedGameLore,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LoreTier::OfficialCanon => "OFFICIAL CANON",
            LoreTier::CommunitySubCanon => "COMMUNITY SUB-CANON",
            LoreTier::PostulatedGameLore => "POSTULATED (OPEN)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoreCategory {
    WorldAndCosmology,
    TimeAndCalendar,
    GeographyAndCities,
    FactionsAndIndustry,
    FornfemismAndVaagi,
    FloraFaunaAndFood,
    TechArmsAndTransit,
    CultureAndFolklore,
    OpenGapsAndProposals,
}

impl LoreCategory {
    pub const ALL: &'static [LoreCategory] = &[
        LoreCategory::WorldAndCosmology,
        LoreCategory::TimeAndCalendar,
        LoreCategory::GeographyAndCities,
        LoreCategory::FactionsAndIndustry,
        LoreCategory::FornfemismAndVaagi,
        LoreCategory::FloraFaunaAndFood,
        LoreCategory::TechArmsAndTransit,
        LoreCategory::CultureAndFolklore,
        LoreCategory::OpenGapsAndProposals,
    ];

    pub fn label(self) -> &'static str {
        match self {
            LoreCategory::WorldAndCosmology => "World & Cosmology",
            LoreCategory::TimeAndCalendar => "Time & Calendar",
            LoreCategory::GeographyAndCities => "Geography & Cities",
            LoreCategory::FactionsAndIndustry => "Factions & Industry",
            LoreCategory::FornfemismAndVaagi => "Fornfemism & Vaagi",
            LoreCategory::FloraFaunaAndFood => "Flora, Fauna & Food",
            LoreCategory::TechArmsAndTransit => "Tech, Arms & Transit",
            LoreCategory::CultureAndFolklore => "Culture & Folklore",
            LoreCategory::OpenGapsAndProposals => "Open Gaps & Proposals",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LoreEntry {
    pub id: &'static str,
    pub title: &'static str,
    pub category: LoreCategory,
    pub tier: LoreTier,
    pub attribution: &'static str,
    pub summary: &'static str,
    pub details: &'static str,
}

pub fn lore_compendium() -> &'static [LoreEntry] {
    &LORE_ENTRIES
}

static LORE_ENTRIES: [LoreEntry; 27] = [
    // -------------------------------------------------------------------------
    // OFFICIAL CANON (jeffiot.net/tetra + Jeffiot Word-of-God)
    // -------------------------------------------------------------------------
    LoreEntry {
        id: "canon-four-faces",
        title: "The Four Triangular Faces",
        category: LoreCategory::WorldAndCosmology,
        tier: LoreTier::OfficialCanon,
        attribution: "Jeffiot (jeffiot.net/tetra)",
        summary: "Humanity lives inside Innangaard, a flat triangular valley roughly Earth-sized, while Chasma, Perata, and Neder remain harsh, blocked, or dark.",
        details: "Innangaard (yellow) holds all permanent towns, rail lines, and farmlands behind a massive mountain rim. Chasma (red) is rocky desert accessed only through VEGAB's tunnel breakthrough and crowded with temporary mining camps. Perata (green) sits behind insurmountable peaks beyond Chasma. Neder (blue) faces permanently away from the sun and stays dark.",
    },
    LoreEntry {
        id: "canon-bloom-morker",
        title: "Bloom, Morker, and Clunk-Lights",
        category: LoreCategory::TimeAndCalendar,
        tier: LoreTier::OfficialCanon,
        attribution: "Jeffiot (jeffiot.net/tetra)",
        summary: "One Tetra-year equals three Earth years: one-third unbroken daylight (Bloom) followed by two-thirds continuous darkness (Morker).",
        details: "There are no daily sunrises or sunsets. During Morker, cities run on mechanical Vilhalmite-powered streetlamps whose heavy switch-on sound marks the start and end of artificial days (Clunk-lights). Major holidays track the four turnings: Sigurdagfest (start of Bloom), Bloom Peak, Samhainnacht (lanterns on water at Morker start), and Yule (mid-Morker).",
    },
    LoreEntry {
        id: "canon-vegab-vilhalmite",
        title: "VEGAB and the Vilhalmite Crisis",
        category: LoreCategory::FactionsAndIndustry,
        tier: LoreTier::OfficialCanon,
        attribution: "Jeffiot (jeffiot.net/tetra)",
        summary: "Vilhälmine Extraction Group AB holds a total monopoly on Chasma's radioactive crystal energy, and reserves are visibly running dry.",
        details: "Before Chasma's breakthrough, Vilhalmite was scarce; afterward it powered trains, city clunk-lights, heaters, and factories. VEGAB treats Chasma miners as short-right contractors rather than employees and denies proven radiation hazards ('Vilhalmine is Vilhamours'). Now VEGAB probes across Chasma show empty veins, driving urgent plans to pierce Perata.",
    },
    LoreEntry {
        id: "canon-fornfemism-saints",
        title: "Fornfemism and the Five Saints",
        category: LoreCategory::FornfemismAndVaagi,
        tier: LoreTier::OfficialCanon,
        attribution: "Jeffiot (jeffiot.net/tetra)",
        summary: "Forn ('ancient/former') + Fem ('Five'): one core faith with no deity, built around five Saints assigned to citizens by age five.",
        details: "Citizens bear a Saint surname like 'Corine of Valeda'. Four Saints have open scripture: Milena of Love (warmth, family, traditional custom), Phobos of Truth (clarity, intellect, austerity), Vlad of Power (ambition, wealth, ruthlessness), and Valeda of Vaagi (mysticism, omen, inner truth). Scriptures and statues of The Fifth were erased; some claim The Fifth has not lived yet, while rebel youths swear off all Saints.",
    },
    LoreEntry {
        id: "canon-vaagi-achronia",
        title: "Vaagi, Valders, and Achronia Syndrome",
        category: LoreCategory::FornfemismAndVaagi,
        tier: LoreTier::OfficialCanon,
        attribution: "Jeffiot (jeffiot.net/tetra)",
        summary: "Vaagi acts like a latent sixth sense with glowing visions; Achronia scrambles past and future memories in one brain.",
        details: "True Valders experience prophetic metaphor visions and often rise to fame. Achronia Syndrome causes citizens to remember events that have not happened yet alongside fractured past memories, slowly losing linear present reality. Theories blame Vilhalmite radiation, allergic mutation to Vaagi, or interference from The Fifth.",
    },
    LoreEntry {
        id: "canon-asterholm-fjellvik",
        title: "Asterholm, Political Council, Fjellvik, and TTV",
        category: LoreCategory::GeographyAndCities,
        tier: LoreTier::OfficialCanon,
        attribution: "Jeffiot (jeffiot.net/tetra)",
        summary: "Innangaard has no borders or nations: just the Political Council in Asterholm, state TV (TTV), and stubborn holdouts like Fjellvik.",
        details: "Asterholm sits in the wealthy northern apex under the top 1%, housing the Political Council (15-25 suits in a gray building, where major VEGAB shareholders sit) and TTV broadcast towers. Near the mountain approach to Chasma, Fjellvik ('the furthest establishment') refused buyouts, leaving VEGAB to excavate a pit all around its spire.",
    },
    LoreEntry {
        id: "canon-wog-subcanon",
        title: "Sub-Canon Policy and Linguistic Kitbash",
        category: LoreCategory::CultureAndFolklore,
        tier: LoreTier::OfficialCanon,
        attribution: "Jeffiot (Discord Word-of-God, Nov 2026)",
        summary: "Jeffiot treats community worldbuilding like SCP sub-canons and advises kitbashing European roots rather than borrowing raw Swedish.",
        details: "Jeffiot explicitly declined to police community canon, encouraging SCP-style parallel interpretations alongside jeffiot.net/tetra. Place and citizen names blend Swedish, Finnish, Dutch, German, Latin, Polish, and Russian phonetics until they sound distinctly Tetran. An early cut concept placed a high rim mountain toward Perata where climbers floated into space.",
    },

    // -------------------------------------------------------------------------
    // COMMUNITY SUB-CANON (Jeffiot Clubhouse Discord through Dec 9, 2026)
    // -------------------------------------------------------------------------
    LoreEntry {
        id: "comm-countdown-clocks",
        title: "Bloom/Morker Hour Countdown Clocks",
        category: LoreCategory::TimeAndCalendar,
        tier: LoreTier::CommunitySubCanon,
        attribution: "Taru, Jerre of Valeda (Discord)",
        summary: "Districts count hours remaining until the next season flip: 8,760h down to 0 in Bloom, and 17,520h down to 0 in Morker.",
        details: "Because unbroken daylight and darkness erase solar days, lower-income plazas erect large mechanical countdown monoliths ticking down remaining hours until the next light flip. TTV channel sign-offs and VEGAB shift bells reinforce shared sleep schedules in place of dawn and dusk.",
    },
    LoreEntry {
        id: "comm-tetral-calendar",
        title: "The Tetral Calendar & 36-Hour Cycles",
        category: LoreCategory::TimeAndCalendar,
        tier: LoreTier::CommunitySubCanon,
        attribution: "Yonder of Vaagi, RecloySo, Ender665, the almighty one, Leah of Milena, Jerre of Valeda, EuroM.",
        summary: "1,095 thirty-six-hour cycles divide the 3-year Tetral rotation into 12 months grouped by 4 Bloom, 4 First Morker, and 4 Second Morker.",
        details: "Twelve Tetral years form a Dodecade (36 Earth years) tracked as Dod/Year/Mon/Day (e.g. 54/3/8/79). Every fourth month inserts a 92nd partial-Bloom festival day. Workers rotate shared light and heater shifts with neighbors. Youths count trimesters or Bloom/Yule ticks to match Earth age equivalents while elders count full rotations.",
    },
    LoreEntry {
        id: "comm-solar-luna",
        title: "Solar Grazing & Moon L'una Eclipses",
        category: LoreCategory::WorldAndCosmology,
        tier: LoreTier::CommunitySubCanon,
        attribution: "Nemi, Yegor_Mechanic, Jerre of Valeda, Leah of Milena, rocketgirl, EuroM.",
        summary: "Great rim mountains and axial tilt carve a 1/3 Bloom arc instead of 50% flat illumination, while elliptical Moon L'una casts red trapezoidal eclipses.",
        details: "3D geometric tests proved parallel rays hit 50% of a bare tetrahedron. Community models resolve the 1/3 Bloom rule via off-axis tilt, towering edge ridges, atmospheric refraction, and gravity time dilation. West of Chasma's mountain pass, a cleft throws an early-Bloom streak. Moon L'una ('one side') loops every 3 years.",
    },
    LoreEntry {
        id: "comm-urban-kuppels",
        title: "Car-Free Rail Towns & Kuppel Domes",
        category: LoreCategory::GeographyAndCities,
        tier: LoreTier::CommunitySubCanon,
        attribution: "RecloySo (Discord)",
        summary: "Turn-of-the-20th-century pedestrian/bike/carriage towns linked by rail, topped by concrete Kuppel civic domes in middle and upper sectors.",
        details: "Streets have no everyday private cars; cargo and commuters rely on footways, bicycles, horse carriages, and heavy rail (IGR). Upper districts house libraries, halls, and laboratories under megalithic concrete Kuppel shells to cut fragile exterior glass, while apartments mount motorized dark blinds for Bloom sleep.",
    },
    LoreEntry {
        id: "comm-dynasties-palace",
        title: "Dynasties of Innangaard & Bottes Sales",
        category: LoreCategory::GeographyAndCities,
        tier: LoreTier::CommunitySubCanon,
        attribution: "rocketgirl, lo-fi the token Valder (Discord)",
        summary: "Graffiti claims lost pre-Council Dynasties still steer Asterholm, centered on the empty Nameless Palace and nocturnal repair collectives.",
        details: "Visitors can walk through Asterholm's empty Nameless Palace, bare except for a solitary coat of arms in the entry hall. Clandestine urban collectives (masked behind underground party crews dubbed Bottes Sales) slip into civic monuments after hours to secretly mend stonework and project unlicensed music and film.",
    },
    LoreEntry {
        id: "comm-atlas-sites",
        title: "Expanded Atlas: Katabasis, Skithala & Beacon",
        category: LoreCategory::GeographyAndCities,
        tier: LoreTier::CommunitySubCanon,
        attribution: "ButterD, rocketgirl, JoeKickAss of Phobos, brycedaroni, Izu",
        summary: "Community cartography maps Katabasis in the deep south, Skithala near Laaria, Forstgruvan's early seam, and Asterholm's Grand Beacon.",
        details: "Katabasis is a southern subterranean mining and textile town now pinched by corporate buyouts; Skithala marks an industrial slum belt beside Laaria; Suthorpe lines the coast; Forstgruvan marks an early frontier Chasma cut. In the Point, The Grand Beacon mixes a vertical searchlight with Innangaard-wide ELF radio, while explorer Birkley of Valeda claimed Neder hides a hollow inner pit.",
    },
    LoreEntry {
        id: "comm-femasbok-myth",
        title: "The Femasbok & Creation Myth",
        category: LoreCategory::FornfemismAndVaagi,
        tier: LoreTier::CommunitySubCanon,
        attribution: "RecloySo (Discord: The Creation Myth / The Femasbok)",
        summary: "Scripture tells of King Villani's Old World bursting like overripe fruit until one stray seed grew Tetra's clay, seas, and early folk.",
        details: "Note: The community Google Doc explores both 'Fornfemism' and 'Formfemism' while Jeffiot's site spells Fornfemism. In the myth, circular Old World cities lit by sphere-towers collapsed under King Villani's decadence. Tetra's seed collected floating sky-chips, rooted water and clay, and bred invisible Malins alongside furred Morker-hardy creatures.",
    },
    LoreEntry {
        id: "comm-saint-changing",
        title: "Aspect Titles, Non-Conformists & Valder Math",
        category: LoreCategory::FornfemismAndVaagi,
        tier: LoreTier::CommunitySubCanon,
        attribution: "rocketgirl, lokiduck, the breaking of BABEL, JoeKickAss of Phobos, Yaboiheaf",
        summary: "Citizens mix Saint names and aspect titles ('Marat of Truth'), youths swap Saints in rebellion, and Valders read branching probability radii.",
        details: "Depending on region and class, names cite either the Saint or principle ('of Truth' vs 'of Phobos'), while counterculture punks sometimes swap Saints outright. Valders perceive branching structural/causal outcomes ('radii of action') at the cost of linear personal memory. Yaboiheaf models Achronia as local reality-slippage (duplicated keys, doors opening early).",
    },
    LoreEntry {
        id: "comm-historical-gaps",
        title: "The Historical Gaps & Law of Fives",
        category: LoreCategory::FornfemismAndVaagi,
        tier: LoreTier::CommunitySubCanon,
        attribution: "tuku, rocketgirl, Lumi (GushyGwar), Red Slendy",
        summary: "Shared records drop missing blocks like 501-523 (and 167-174 / 454-455 / 550-578), leading theorists to suspect world-scale Achronia or Council purges.",
        details: "Lumi mapped VEGAB's Chasma breakthrough around 67 Tetran years after initial exhaustion warnings and roughly 7 years before shortages hit household power, placing systemic collapse 7 to 20 Tetran years ahead. Red Slendy cataloged repeating 5 and 23 motifs (5 Saints, 5 classes, 15-25 Councilors, 23-year gap).",
    },
    LoreEntry {
        id: "comm-military-pmcs",
        title: "Ceremonial Guards, PMCs & Armorers",
        category: LoreCategory::TechArmsAndTransit,
        tier: LoreTier::CommunitySubCanon,
        attribution: "Jerre of Valeda, Relvean, HJ_FiveNine",
        summary: "Asterholm's tiny ceremonial guard leaves border and convoy security to corporate PMCs armed with 1800s-1980s Nordic/frontier hardware.",
        details: "Rebels carry mismatched automatic rifles in southern borderland hills while PMCs protect freight. Small arms follow three main houses: Rovfagel (legacy civilian hunting rifles and shotguns), Sjobacke Maskinforetag / SMF (military sidearms and automatics), and Arkon (stamped, mud-tolerant Chasma frontier guns).",
    },
    LoreEntry {
        id: "comm-vegabis-vfuel",
        title: "VEGABIS Mainframes & V-Fuel Rotor Ships",
        category: LoreCategory::TechArmsAndTransit,
        tier: LoreTier::CommunitySubCanon,
        attribution: "Ender665, JoeKickAss of Phobos, Jerre of Valeda, phiranaplant",
        summary: "VEGABIS builds Vilhalmite-coupled computing hardware, while depleting V-fuel pushes coastal shipping back toward Flettner rotor sails.",
        details: "Non-Vilhälmite electromechanical rivals stay slower but survive isotope droughts and local Achronia glitches. On open coastal waters, V-fuel boilers still trail toxic green exhaust on wealthy cutters while freighters retrofit spinning rotor sails. Scavenged sci-fi fragments ('Project POINT') even speculate an ancient extraction origin.",
    },
    LoreEntry {
        id: "comm-flora-fauna-food",
        title: "Morker Mycoprotein, Bierock, Jerboas & Gliders",
        category: LoreCategory::FloraFaunaAndFood,
        tier: LoreTier::CommunitySubCanon,
        attribution: "Leah of Milena, Brnger, G U N of Vlad, mira, THEBENSTER, Spear, ireneh",
        summary: "Crops bank Bloom energy underground; miners survive on baked bierocks and cave mushrooms while bandits ride blind echolocating jerboas.",
        details: "Perennial plants pull soil-stored sugars through two-year darkness as wild herds hibernate and barn stock depend on stored hay. Kitchens rely on cellar mycoprotein fungi and bierocks (yeast dough stuffed with whatever protein and roots survive). Across Chasma, smugglers mount giant blind jerboas while nocturnal 4-winged Gliders and heavy Goliaths haunt outer rims.",
    },
    LoreEntry {
        id: "comm-slang-music-folklore",
        title: "Shard Slang, Class Music & Queen Nocturna",
        category: LoreCategory::CultureAndFolklore,
        tier: LoreTier::CommunitySubCanon,
        attribution: "Yonder of Vaagi, RecloySo, KnowledgeCat247, xbox 720, the almighty one",
        summary: "Directions run Peakward, Flatward, Redward, and Greenward; music splits from slum pickaxe folk-punk to cold Mollstadt synth.",
        details: "Commoners call the world 'The Shard' and mock useless outsiders as 'Shrags'. Slum taverns hammer out washtub bass and work songs; middle towns trade acoustic rock and chamber strings; northern elites cue Devo/A-ha-style synth and post-punk (Fjellvik tapes). Near Yule, children watch Perata's horizon for pale-blue Nocturna (222.5 cm) astride her antlered Gatuu.",
    },

    // -------------------------------------------------------------------------
    // POSTULATED GAME LORE (Open Proposals Filling In-Game Survival Gaps)
    // -------------------------------------------------------------------------
    LoreEntry {
        id: "prop-currency-scrip",
        title: "Kronmark (KM) & VEGAB Company Scrip",
        category: LoreCategory::OpenGapsAndProposals,
        tier: LoreTier::PostulatedGameLore,
        attribution: "Game Proposal (Open for Community Review)",
        summary: "Municipal trade uses stamped brass/paper Kronmarks while Chasma labor camps lock contractors into company-store Scrip.",
        details: "Postulated gap-fill: Asterholm and Innangaard rail towns price rations and timber in Kronmarks (KM), whereas VEGAB compounds issue punch-stamped Scrip (VS) redeemable only for canteen rations, filter masks, and barracks bunks. Turning Scrip into Kronmarks carries a 35% broker cut in Breakthrough Pass.",
    },
    LoreEntry {
        id: "prop-medicine-chelation",
        title: "Iron-Salt Chelation & Shift-Calm Tonics",
        category: LoreCategory::OpenGapsAndProposals,
        tier: LoreTier::PostulatedGameLore,
        attribution: "Game Proposal (Open for Community Review)",
        summary: "Ferric-kelp chelation tablets scrub early Vilhalmite dust; 'Shift-Calm' sedatives only mask late Achronia memory drift.",
        details: "Postulated gap-fill: Coastal iodine kelp and bog iron pressed into bitter 'Iron-Salt' tabs flush acute dust absorption before cellular binding sets in. Clinic apothecaries also distill Valeda Valerian tinctures to steady hand tremor, while VEGAB issues Shift-Calm pills that dull nightmares without stopping Achronia progression.",
    },
    LoreEntry {
        id: "prop-lantern-fuels",
        title: "V-Cell Lamps vs Tallow Storm Lanterns",
        category: LoreCategory::OpenGapsAndProposals,
        tier: LoreTier::PostulatedGameLore,
        attribution: "Game Proposal (Open for Community Review)",
        summary: "Sealed V-cell hand lamps burn bright across two-year Morker at a faint dose cost; tallow and coal-oil lamps run rad-free but flicker in wind.",
        details: "Postulated gap-fill: Rich citizens carry shielded brass V-cells rated for thousands of hours, whereas Lower Third scavengers burn mutton tallow or shale kerosene in tin storm lanterns paired with pressed peat-and-coke brazier stoves inside boarded rooms.",
    },
    LoreEntry {
        id: "prop-rail-timetables",
        title: "IGR 36h Bell Loops & Armored Ore Convoys",
        category: LoreCategory::OpenGapsAndProposals,
        tier: LoreTier::PostulatedGameLore,
        attribution: "Game Proposal (Open for Community Review)",
        summary: "Public IGR steam-and-V passenger trains sync to the 36-hour town bell; freight convoys seal contractor cars through Breakthrough Pass.",
        details: "Postulated gap-fill: Innangaard Grand Rail posts departure boards by Countdown Hours remaining rather than sunrise times. Contractors riding Chasma transfers travel in slatted third-class boxcars coupled behind PMC guard vans so ore wagons cannot be tapped at steep gradients.",
    },
    LoreEntry {
        id: "prop-rim-weather",
        title: "Rim Shear Gales & Chasma Static Dust",
        category: LoreCategory::OpenGapsAndProposals,
        tier: LoreTier::PostulatedGameLore,
        attribution: "Game Proposal (Open for Community Review)",
        summary: "Edge mountain passes whip katabatic freezing gusts off Neder while charged Chasma silicate haze scrambles cheap compasses and radio.",
        details: "Postulated gap-fill: Explains why neither Perata nor Neder appears mapped inside starting gear. Steep 850m perimeter ridges channel violent shear winds at high altitude, while suspended Chasma ore dust builds electrostatic discharge that blinds magnetic needles and degrades short-range voice relays.",
    },
    LoreEntry {
        id: "prop-salvage-materials",
        title: "Reclaimed Building Grades & Blackout Tarps",
        category: LoreCategory::OpenGapsAndProposals,
        tier: LoreTier::PostulatedGameLore,
        attribution: "Game Proposal (Open for Community Review)",
        summary: "Walk-in structural pieces break down into five canonical salvage grades tied to biome and social tier.",
        details: "Postulated gap-fill: Matches the in-game Zomboid/Node-Beam building system: Fjell-Timber (northern forests & trusses), Stucco-Brick (Molstadt & Euro tenements), Reclaimed Sheet Tin (Lower Third shanties), VEGAB Composite Plates (Chasma rigs), and Waxed Blackout Tarp (for blocking Bloom glare or sealing cold drafts).",
    },
    LoreEntry {
        id: "prop-daily-idioms",
        title: "Everyday Greetings Without Sunrises",
        category: LoreCategory::OpenGapsAndProposals,
        tier: LoreTier::PostulatedGameLore,
        attribution: "Game Proposal (Open for Community Review)",
        summary: "Instead of 'good morning' or 'tomorrow', Tetran townsfolk say 'next bell', 'safe shift', 'stay Peakward', and 'keep your lamp dry'.",
        details: "Postulated gap-fill: Gives NPC dialogue natural non-solar phrasing across Bloom and Morker. Miners sign off with 'count your bells' or 'see you at flip', while skeptics mutter 'don't let the Fifth count you' when a tunnel groans or a countdown tower skips a digit.",
    },
];
