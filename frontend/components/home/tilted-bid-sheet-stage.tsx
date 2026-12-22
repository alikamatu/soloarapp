"use client";

import * as React from "react";
import { AnimatePresence, motion } from "motion/react";

import { APPLE_EASE } from "@/components/motion/motion-primitives";

interface SheetLotRow {
  rowNum: string;
  listingId: string;
  model: string;
  grade: string;
  qty: string;
  offer: string;
  active?: boolean;
}

interface DemoWorkbookSheet {
  id: string;
  tabName: string;
  formulaRef: string;
  formulaExpr: string;
  rows: SheetLotRow[];
}

const WORKBOOK_SHEETS: DemoWorkbookSheet[] = [
  {
    id: "122126-1I",
    tabName: "122126-1I.xlsx",
    formulaRef: "E2",
    formulaExpr: '=UNIT_OFFER("VZ-90418", 648.00)',
    rows: [
      {
        rowNum: "02",
        listingId: "VZ-90418",
        model: "iPhone 16 Pro Max 256GB",
        grade: "A1",
        qty: "40",
        offer: "$648.00",
        active: true,
      },
      {
        rowNum: "03",
        listingId: "VZ-90419",
        model: "iPhone 16 Pro 128GB",
        grade: "A1",
        qty: "65",
        offer: "$542.00",
      },
      {
        rowNum: "04",
        listingId: "VZ-90422",
        model: "iPhone 15 Pro Max 256GB",
        grade: "B1",
        qty: "30",
        offer: "$486.00",
      },
      {
        rowNum: "05",
        listingId: "VZ-90427",
        model: "iPhone 15 128GB",
        grade: "A2",
        qty: "85",
        offer: "$358.00",
      },
      {
        rowNum: "06",
        listingId: "VZ-90431",
        model: "iPhone 14 Pro 256GB",
        grade: "B1",
        qty: "50",
        offer: "$319.00",
      },
      {
        rowNum: "07",
        listingId: "VZ-90436",
        model: "iPhone 14 128GB",
        grade: "A2",
        qty: "110",
        offer: "$264.00",
      },
      {
        rowNum: "08",
        listingId: "VZ-90442",
        model: "iPhone 13 128GB",
        grade: "B2",
        qty: "95",
        offer: "$212.00",
      },
    ],
  },
  {
    id: "122126-2T",
    tabName: "122126-2T.xlsx",
    formulaRef: "E2",
    formulaExpr: '=UNIT_OFFER("VZ-91204", 792.00)',
    rows: [
      {
        rowNum: "02",
        listingId: "VZ-91204",
        model: "iPad Pro 13 M4 256GB",
        grade: "A1",
        qty: "24",
        offer: "$792.00",
        active: true,
      },
      {
        rowNum: "03",
        listingId: "VZ-91208",
        model: "Galaxy S24 Ultra 256GB",
        grade: "A1",
        qty: "45",
        offer: "$584.00",
      },
      {
        rowNum: "04",
        listingId: "VZ-91211",
        model: "Pixel 9 Pro XL 256GB",
        grade: "A2",
        qty: "35",
        offer: "$468.00",
      },
      {
        rowNum: "05",
        listingId: "VZ-91215",
        model: "iPad Air 11 M2 128GB",
        grade: "A1",
        qty: "40",
        offer: "$394.00",
      },
      {
        rowNum: "06",
        listingId: "VZ-91219",
        model: "Apple Watch Ultra 2 49mm",
        grade: "A1",
        qty: "28",
        offer: "$436.00",
      },
      {
        rowNum: "07",
        listingId: "VZ-91224",
        model: "Galaxy Tab S9 256GB",
        grade: "B1",
        qty: "32",
        offer: "$348.00",
      },
      {
        rowNum: "08",
        listingId: "VZ-91229",
        model: "iPad 10th Gen 64GB",
        grade: "A2",
        qty: "75",
        offer: "$218.00",
      },
    ],
  },
  {
    id: "122126-4I",
    tabName: "122126-4I.xlsx",
    formulaRef: "E2",
    formulaExpr: '=UNIT_OFFER("VZ-92801", 514.00)',
    rows: [
      {
        rowNum: "02",
        listingId: "VZ-92801",
        model: "iPhone 16 Plus 256GB",
        grade: "DNC",
        qty: "55",
        offer: "$514.00",
        active: true,
      },
      {
        rowNum: "03",
        listingId: "VZ-92805",
        model: "iPhone 16 128GB",
        grade: "DNC",
        qty: "90",
        offer: "$446.00",
      },
      {
        rowNum: "04",
        listingId: "VZ-92809",
        model: "Galaxy Z Fold6 256GB",
        grade: "A1",
        qty: "18",
        offer: "$738.00",
      },
      {
        rowNum: "05",
        listingId: "VZ-92814",
        model: "iPhone 15 Plus 128GB",
        grade: "DND",
        qty: "60",
        offer: "$372.00",
      },
      {
        rowNum: "06",
        listingId: "VZ-92818",
        model: "AirPods Pro 2 USB-C",
        grade: "A1",
        qty: "120",
        offer: "$118.00",
      },
      {
        rowNum: "07",
        listingId: "VZ-92823",
        model: "Galaxy S24+ 256GB",
        grade: "A2",
        qty: "48",
        offer: "$462.00",
      },
      {
        rowNum: "08",
        listingId: "VZ-92829",
        model: "Pixel 9 128GB",
        grade: "B1",
        qty: "64",
        offer: "$334.00",
      },
    ],
  },
];

/**
 * Architectural 3D-tilted SVG bid-sheet stage with smooth directional slide-fade transitions
 * and seamless CSS-variable edge dissolve into `--background` for Light, Dark, and System themes.
 */
export function TiltedBidSheetStage() {
  const [activeIdx, setActiveIdx] = React.useState(0);
  const fadeId = React.useId().replace(/:/g, "");

  React.useEffect(() => {
    const timer = window.setInterval(() => {
      setActiveIdx((prev) => (prev + 1) % WORKBOOK_SHEETS.length);
    }, 3800);
    return () => window.clearInterval(timer);
  }, []);

  const activeSheet = WORKBOOK_SHEETS[activeIdx];
  const topGradId = `sheet-fade-top-${fadeId}`;
  const bottomGradId = `sheet-fade-bottom-${fadeId}`;
  const rightGradId = `sheet-fade-right-${fadeId}`;

  return (
    <div
      className="relative -mx-5 h-[300px] w-[calc(100%+2.5rem)] select-none overflow-hidden bg-background sm:mx-0 sm:h-[370px] sm:w-full lg:-mr-12 lg:h-[560px] lg:w-[calc(100%+3rem)]"
      aria-hidden="true"
    >
      {/* 3D Architectural Perspective Stage */}
      <div
        className="absolute inset-0 flex items-start justify-start pt-11 pl-5 sm:pt-14 sm:pl-6 lg:items-center lg:pt-0 lg:pl-6"
        style={{ perspective: "1600px" }}
      >
        <div
          className="relative w-[440px] shrink-0 origin-center sm:w-[580px] lg:w-[660px]"
          style={{
            transform: "rotateX(16deg) rotateY(-13deg) rotateZ(-7.5deg)",
            transformStyle: "preserve-3d",
          }}
        >
          {/* Back Architectural Sheet Plane (Depth Layer 3) */}
          <motion.div
            initial={{ opacity: 0, x: 72, y: 40 }}
            animate={{ opacity: 1, x: 32, y: -20 }}
            transition={{ duration: 0.75, delay: 0.04, ease: APPLE_EASE }}
            className="pointer-events-none absolute inset-0"
          >
            <svg
              viewBox="0 0 680 440"
              className="h-auto w-full"
              xmlns="http://www.w3.org/2000/svg"
            >
              <rect width="680" height="440" fill="var(--muted)" />
              <rect width="680" height="34" fill="var(--secondary)" />
              <rect x="18" y="12" width="76" height="10" fill="var(--accent)" />
              <rect x="106" y="12" width="64" height="10" fill="var(--accent)" />
            </svg>
          </motion.div>

          {/* Middle Architectural Sheet Plane (Depth Layer 2) */}
          <motion.div
            initial={{ opacity: 0, x: 52, y: 26 }}
            animate={{ opacity: 1, x: 16, y: -10 }}
            transition={{ duration: 0.75, delay: 0.11, ease: APPLE_EASE }}
            className="pointer-events-none absolute inset-0"
          >
            <svg
              viewBox="0 0 680 440"
              className="h-auto w-full"
              xmlns="http://www.w3.org/2000/svg"
            >
              <rect width="680" height="440" fill="var(--secondary)" />
              <rect width="680" height="34" fill="var(--accent)" />
            </svg>
          </motion.div>

          {/* Foreground Interactive Live SVG Workbook (Depth Layer 1) */}
          <motion.div
            initial={{ opacity: 0, x: 38, y: 20 }}
            animate={{ opacity: 1, x: 0, y: 0 }}
            transition={{ duration: 0.78, delay: 0.18, ease: APPLE_EASE }}
            className="relative"
          >
            <svg
              viewBox="0 0 680 440"
              className="block h-auto w-full"
              xmlns="http://www.w3.org/2000/svg"
            >
              {/* Base Workbook Surface */}
              <rect width="680" height="440" fill="var(--muted)" />

              {/* Top Workbook Tab Strip */}
              <rect width="680" height="38" fill="var(--secondary)" />

              {/* Mini WessBids Cobalt Square Mark */}
              <rect x="14" y="9" width="20" height="20" fill="var(--primary)" />
              <polygon
                points="17,14 20,14 22.5,24 20,24"
                fill="var(--primary-foreground)"
              />
              <polygon
                points="20,24 24,16.5 26,16.5 22.5,24"
                fill="var(--primary-foreground)"
              />
              <polygon
                points="24,16.5 26,16.5 28.5,24 26,24"
                fill="var(--primary-foreground)"
              />
              <polygon
                points="26,24 28.5,14 31,14 28.5,24"
                fill="var(--primary-foreground)"
              />

              {/* Workbook Sheet Tabs */}
              {WORKBOOK_SHEETS.map((sheet, idx) => {
                const tabX = 48 + idx * 134;
                const isSelected = idx === activeIdx;
                return (
                  <g
                    key={sheet.id}
                    onClick={() => setActiveIdx(idx)}
                    style={{ cursor: "pointer" }}
                  >
                    <rect
                      x={tabX}
                      y="0"
                      width="130"
                      height="38"
                      fill={isSelected ? "var(--primary)" : "var(--secondary)"}
                    />
                    <text
                      x={tabX + 65}
                      y="23"
                      textAnchor="middle"
                      fill={
                        isSelected
                          ? "var(--primary-foreground)"
                          : "var(--muted-foreground)"
                      }
                      fontSize="11.5"
                      fontWeight={isSelected ? "600" : "500"}
                      fontFamily="var(--font-mono)"
                    >
                      {sheet.tabName}
                    </text>
                  </g>
                );
              })}

              {/* IQR Price Guard Indicator Pill */}
              <rect
                x="536"
                y="8"
                width="130"
                height="22"
                fill="var(--success-soft)"
              />
              <rect x="546" y="16" width="6" height="6" fill="var(--success)" />
              <text
                x="560"
                y="23"
                fill="var(--success)"
                fontSize="10"
                fontWeight="700"
                letterSpacing="0.06em"
                fontFamily="var(--font-mono)"
              >
                PRICE GUARD ON
              </text>

              {/* Formula Bar */}
              <rect x="0" y="38" width="680" height="32" fill="var(--card)" />
              <rect
                x="0"
                y="38"
                width="54"
                height="32"
                fill="var(--primary-soft)"
              />
              <text
                x="27"
                y="58"
                textAnchor="middle"
                fill="var(--primary)"
                fontSize="11"
                fontWeight="700"
                fontFamily="var(--font-mono)"
              >
                {activeSheet.formulaRef}
              </text>
              <text
                x="72"
                y="58"
                fill="var(--muted-foreground)"
                fontSize="11"
                fontWeight="600"
                fontFamily="var(--font-mono)"
              >
                fx
              </text>
              <text
                x="98"
                y="58"
                fill="var(--foreground)"
                fontSize="11.5"
                fontWeight="500"
                fontFamily="var(--font-mono)"
              >
                {activeSheet.formulaExpr}
              </text>
              <rect
                x="0"
                y="69"
                width="680"
                height="1"
                fill="var(--secondary)"
              />

              {/* Excel Column Coordinate Strip (A - E) */}
              <rect x="0" y="70" width="680" height="24" fill="var(--muted)" />
              <text
                x="27"
                y="86"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10"
                fontWeight="600"
                fontFamily="var(--font-mono)"
              >
                #
              </text>
              <text
                x="110"
                y="86"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10"
                fontWeight="600"
                fontFamily="var(--font-mono)"
              >
                A
              </text>
              <text
                x="306"
                y="86"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10"
                fontWeight="600"
                fontFamily="var(--font-mono)"
              >
                B
              </text>
              <text
                x="470"
                y="86"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10"
                fontWeight="600"
                fontFamily="var(--font-mono)"
              >
                C
              </text>
              <text
                x="530"
                y="86"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10"
                fontWeight="600"
                fontFamily="var(--font-mono)"
              >
                D
              </text>
              <rect
                x="560"
                y="70"
                width="120"
                height="24"
                fill="var(--primary-soft)"
              />
              <text
                x="620"
                y="86"
                textAnchor="middle"
                fill="var(--primary)"
                fontSize="10"
                fontWeight="700"
                fontFamily="var(--font-mono)"
              >
                E
              </text>

              {/* Sheet Header Row (Row 01) */}
              <rect
                x="0"
                y="94"
                width="680"
                height="34"
                fill="var(--secondary)"
              />
              <text
                x="27"
                y="115"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10.5"
                fontWeight="600"
                fontFamily="var(--font-mono)"
              >
                01
              </text>
              <text
                x="68"
                y="115"
                fill="var(--muted-foreground)"
                fontSize="10.5"
                fontWeight="700"
                letterSpacing="0.06em"
                fontFamily="var(--font-mono)"
              >
                LISTING ID
              </text>
              <text
                x="180"
                y="115"
                fill="var(--muted-foreground)"
                fontSize="10.5"
                fontWeight="700"
                letterSpacing="0.06em"
                fontFamily="var(--font-mono)"
              >
                DEVICE DESCRIPTION
              </text>
              <text
                x="470"
                y="115"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10.5"
                fontWeight="700"
                letterSpacing="0.06em"
                fontFamily="var(--font-mono)"
              >
                GRADE
              </text>
              <text
                x="530"
                y="115"
                textAnchor="middle"
                fill="var(--muted-foreground)"
                fontSize="10.5"
                fontWeight="700"
                letterSpacing="0.06em"
                fontFamily="var(--font-mono)"
              >
                QTY
              </text>
              <rect
                x="560"
                y="94"
                width="120"
                height="34"
                fill="var(--primary-soft)"
              />
              <text
                x="620"
                y="115"
                textAnchor="middle"
                fill="var(--primary)"
                fontSize="10.5"
                fontWeight="700"
                letterSpacing="0.06em"
                fontFamily="var(--font-mono)"
              >
                UNIT OFFER
              </text>

              {/* Animated Slide-Fading Lot Rows */}
              <AnimatePresence mode="wait">
                <motion.g
                  key={activeSheet.id}
                  initial={{ opacity: 0, x: 26 }}
                  animate={{ opacity: 1, x: 0 }}
                  exit={{ opacity: 0, x: -24 }}
                  transition={{ duration: 0.42, ease: APPLE_EASE }}
                >
                  {activeSheet.rows.map((row, rIdx) => {
                    const rowY = 128 + rIdx * 44;
                    const rowFill =
                      rIdx % 2 === 0 ? "var(--card)" : "var(--muted)";
                    return (
                      <g key={row.listingId}>
                        <rect
                          x="0"
                          y={rowY}
                          width="680"
                          height="43"
                          fill={rowFill}
                        />
                        {/* Row Number Gutter */}
                        <rect
                          x="0"
                          y={rowY}
                          width="54"
                          height="43"
                          fill="var(--muted)"
                        />
                        <text
                          x="27"
                          y={rowY + 26}
                          textAnchor="middle"
                          fill="var(--muted-foreground)"
                          fontSize="11"
                          fontFamily="var(--font-mono)"
                        >
                          {row.rowNum}
                        </text>

                        {/* Listing ID */}
                        <text
                          x="68"
                          y={rowY + 26}
                          fill="var(--foreground)"
                          fontSize="12"
                          fontWeight="600"
                          fontFamily="var(--font-mono)"
                        >
                          {row.listingId}
                        </text>

                        {/* Device Model */}
                        <text
                          x="180"
                          y={rowY + 26}
                          fill="var(--foreground)"
                          fontSize="13"
                          fontWeight="500"
                          fontFamily="var(--font-sans)"
                        >
                          {row.model}
                        </text>

                        {/* Grade Chip */}
                        <rect
                          x="448"
                          y={rowY + 11}
                          width="44"
                          height="21"
                          fill="var(--secondary)"
                        />
                        <text
                          x="470"
                          y={rowY + 25}
                          textAnchor="middle"
                          fill="var(--foreground)"
                          fontSize="10.5"
                          fontWeight="700"
                          fontFamily="var(--font-mono)"
                        >
                          {row.grade}
                        </text>

                        {/* Quantity */}
                        <text
                          x="530"
                          y={rowY + 26}
                          textAnchor="middle"
                          fill="var(--muted-foreground)"
                          fontSize="12"
                          fontWeight="600"
                          fontFamily="var(--font-mono)"
                        >
                          {row.qty}
                        </text>

                        {/* Editable Unit Offer Price Column */}
                        <rect
                          x="560"
                          y={rowY}
                          width="120"
                          height="43"
                          fill={
                            row.active
                              ? "var(--primary)"
                              : "var(--primary-soft)"
                          }
                        />
                        <text
                          x="620"
                          y={rowY + 26}
                          textAnchor="middle"
                          fill={
                            row.active
                              ? "var(--primary-foreground)"
                              : "var(--primary)"
                          }
                          fontSize="13"
                          fontWeight="700"
                          fontFamily="var(--font-mono)"
                        >
                          {row.offer}
                        </text>

                        {/* Active Excel Cell Corner Handle */}
                        {row.active ? (
                          <rect
                            x="673"
                            y={rowY + 36}
                            width="7"
                            height="7"
                            fill="var(--primary-foreground)"
                          />
                        ) : null}

                        {/* Horizontal Grid Hairline */}
                        <rect
                          x="0"
                          y={rowY + 43}
                          width="680"
                          height="1"
                          fill="var(--secondary)"
                        />
                      </g>
                    );
                  })}
                </motion.g>
              </AnimatePresence>

              {/* Vertical Column Hairlines */}
              <rect
                x="54"
                y="70"
                width="1"
                height="370"
                fill="var(--secondary)"
              />
              <rect
                x="166"
                y="70"
                width="1"
                height="370"
                fill="var(--secondary)"
              />
              <rect
                x="438"
                y="70"
                width="1"
                height="370"
                fill="var(--secondary)"
              />
              <rect
                x="502"
                y="70"
                width="1"
                height="370"
                fill="var(--secondary)"
              />
              <rect
                x="559"
                y="70"
                width="1"
                height="370"
                fill="var(--secondary)"
              />
            </svg>
          </motion.div>
        </div>
      </div>

      {/* Seamless Directional Slide-Fade Dissolve Planes (Theme-Reactive via --background) */}
      <svg
        className="pointer-events-none absolute inset-0 h-full w-full"
        preserveAspectRatio="none"
        viewBox="0 0 100 100"
        xmlns="http://www.w3.org/2000/svg"
      >
        <defs>
          <linearGradient id={topGradId} x1="0" y1="0.12" x2="0" y2="0">
            <stop offset="0%" stopColor="var(--background)" stopOpacity="0" />
            <stop offset="100%" stopColor="var(--background)" stopOpacity="1" />
          </linearGradient>
          <linearGradient id={bottomGradId} x1="0" y1="0.44" x2="0" y2="1">
            <stop offset="0%" stopColor="var(--background)" stopOpacity="0" />
            <stop
              offset="64%"
              stopColor="var(--background)"
              stopOpacity="0.76"
            />
            <stop offset="100%" stopColor="var(--background)" stopOpacity="1" />
          </linearGradient>
          <linearGradient id={rightGradId} x1="0.64" y1="0" x2="1" y2="0">
            <stop offset="0%" stopColor="var(--background)" stopOpacity="0" />
            <stop
              offset="68%"
              stopColor="var(--background)"
              stopOpacity="0.76"
            />
            <stop offset="100%" stopColor="var(--background)" stopOpacity="1" />
          </linearGradient>
        </defs>
        <rect x="0" y="0" width="100" height="100" fill={`url(#${topGradId})`} />
        <rect x="0" y="0" width="100" height="100" fill={`url(#${bottomGradId})`} />
        <rect x="0" y="0" width="100" height="100" fill={`url(#${rightGradId})`} />
      </svg>
    </div>
  );
}
