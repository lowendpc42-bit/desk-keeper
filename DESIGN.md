---
name: Orset
description: A light working shell built almost entirely in one neutral scale.
colors:
  ink: "#111111"
  mute: "#6B6B6B"
  structure: "#CFCFCF"
  line: "#E6E6E6"
  ground: "#F2F2F2"
  plate: "#FFFFFF"
  rail: "#FAFAFA"
  accent: "#A6C23F"
  danger: "#B42318"
typography:
  display:
    fontFamily: "Satoshi, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "32px"
    fontWeight: 700
    lineHeight: 1.05
    letterSpacing: "-0.04em"
  title:
    fontFamily: "Satoshi, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 700
    lineHeight: 1.15
    letterSpacing: "-0.03em"
  body:
    fontFamily: "Satoshi, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 400
    lineHeight: 1.45
    letterSpacing: "-0.01em"
  label:
    fontFamily: "Satoshi, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 500
    lineHeight: 1.3
    letterSpacing: "-0.01em"
rounded:
  plate: "18px"
  field: "12px"
  pill: "999px"
  check: "6px"
spacing:
  row: "12px"
  plate: "16px"
  page: "32px"
components:
  button-primary:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.plate}"
    rounded: "{rounded.pill}"
    padding: "0 16px"
    height: "38px"
    typography: "{typography.label}"
  button-primary-hover:
    backgroundColor: "#000000"
    textColor: "{colors.plate}"
    rounded: "{rounded.pill}"
  button-primary-disabled:
    backgroundColor: "{colors.line}"
    textColor: "{colors.mute}"
    rounded: "{rounded.pill}"
  button-secondary:
    backgroundColor: "{colors.plate}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 16px"
    height: "38px"
  button-secondary-hover:
    backgroundColor: "{colors.plate}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
  chip-selected:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.plate}"
    rounded: "{rounded.pill}"
    padding: "0 14px"
    height: "32px"
  chip:
    backgroundColor: "transparent"
    textColor: "{colors.mute}"
    rounded: "{rounded.pill}"
    padding: "0 14px"
    height: "32px"
  field:
    backgroundColor: "{colors.plate}"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    padding: "0 14px 0 36px"
    height: "42px"
  field-focus:
    backgroundColor: "{colors.plate}"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
  card:
    backgroundColor: "{colors.plate}"
    textColor: "{colors.ink}"
    rounded: "{rounded.plate}"
---

# Design System: Orset

## Overview

**Creative North Star: "One neutral scale"**

Orset is a light working surface. Almost every pixel is a step on a single grey ramp, from paper white plates to near-black ink. Black is the only solid a person presses. Olive appears only where something is live: the ring around a ready File button, and the Watching dot.

The ground is a soft radial wash of white over `#F2F2F2`, with a fine noise grain. Work sits on white plates with a hairline and a quiet offset shadow. Type is Satoshi, bold for the page title and the primary action, medium for labels and names.

**Key Characteristics:**

- One neutral ramp carries the whole shell.
- Black pills are the only filled actions.
- Olive is a live signal, never a fill.
- Plates are white, 18px corners, soft shadow.
- Fields turn white with a black edge when focused.

## Colors

The surface is the neutral ramp. Olive and red are signals, not decoration.

### Primary

- **Ink** (#111111): Text, primary buttons, selected chips, the on state of a switch, and the keyboard focus outline.

### Secondary

- **Live olive** (#A6C23F): The ring around a ready primary button, and the Watching dot. It is not a button fill and not body text.

### Neutral

- **Mute** (#6B6B6B): Secondary text, placeholders, quiet actions.
- **Structure** (#CFCFCF): Secondary button borders, scrollbar thumbs, unchecked control edges.
- **Line** (#E6E6E6): Plate borders and row dividers.
- **Ground** (#F2F2F2): The page, with a white radial wash and micro noise.
- **Rail** (#FAFAFA): The side navigation.
- **Plate** (#FFFFFF): Cards, search fields, secondary buttons.

### Named Rules

**The Live Ring Rule.** Olive marks only what is live. A ready File button wears a white gap and then the olive ring. A disabled primary is grey, with no ring.

**The Failure Rule.** A failed row and a destructive confirm use **Danger** (#B42318). Red is a state, not a theme.

## Typography

**Display Font:** Satoshi (self-hosted), with Segoe UI as the fallback.
**Body Font:** Satoshi.
**Label Font:** Satoshi Medium. Numbers in sizes, counts, and times are tabular.

**Character:** Geometric, slightly tight, confident at bold and quiet at medium. One face does every job.

### Hierarchy

- **Display** (700, 32px, line-height 1.05, tracking -0.04em): The page title.
- **Title** (700, 15px): The wordmark and file names.
- **Body** (400, 15px, line-height 1.45): Reading text.
- **Label** (500, 13px): Section labels, filters, meta. Sentence case.

### Named Rules

**The One Face Rule.** Do not introduce a second family for labels or data. Tabular numerals are enough.

## Layout

A fixed side rail (220px) and a scrolling work column. The page title and actions stick to the top of the work column. Below that: search, filter pills, then plates of rows. On a narrow window the rail becomes a top icon bar and the title stacks above the actions. Page padding is 32px, 16px under 840px.

## Elevation & Depth

Depth is a soft offset shadow on white plates, plus the white radial on the ground. Nothing glows except the live olive ring, which is a stroke, not a bloom.

### Shadow Vocabulary

- **Plate** (`0 1px 1px rgba(17, 17, 17, 0.04), 0 10px 28px rgba(17, 17, 17, 0.05)`): White cards, the active nav item, and the search field at rest.

## Shapes

Controls that are pressed are pills. Fields are 12px. Plates are 18px. Checkboxes are 6px. The mark is a black rounded square.

## Components

### Buttons

- **Shape:** Pill.
- **Primary:** Ink fill, white type, 38px tall. Ready state wears the olive ring. Press shortens it slightly. Disabled is `#E6E6E6` with mute type and no ring.
- **Secondary:** White fill, structure border, medium weight. Hover turns the border to ink.
- **Destructive primary:** Danger fill, white type, no olive ring.
- **Text actions:** Ink, bold. Quiet ones are mute.

### Chips

- **Style:** Pill, no border at rest, mute type.
- **State:** Selected is an ink pill with white type.

### Cards / Containers

- **Corner Style:** 18px.
- **Background:** Plate.
- **Shadow Strategy:** The plate shadow.
- **Border:** 1px line.
- **Internal Padding:** 8px 14px on rows.

### Inputs / Fields

- **Style:** White, 12px corners, plate shadow, search icon in mute.
- **Focus:** Black 1px edge, shadow drops away.
- **Caret:** Ink.

### Navigation

Side rail on rail grey. Current page is a white pill with the plate shadow and bold ink. Hover is white. The waiting count is a small ink badge. Under 520px the labels hide and the badge sits on the icon.

### Switch

Off is line grey with a white knob. On is ink. Focus is a black outline.

## Do's and Don'ts

### Do:

- **Do** keep the shell on the neutral ramp: `#FAFAFA`, `#F2F2F2`, `#E6E6E6`, `#CFCFCF`, `#6B6B6B`, `#111111`.
- **Do** use black for anything a person presses as a primary action.
- **Do** keep Satoshi as the only face.

### Don't:

- **Don't** return the shell to a charcoal ground.
- **Don't** fill buttons, chips, or switches with olive.
- **Don't** put olive on body text.
- **Don't** use a second accent, a neon edge, or a hard offset shadow.
