import * as React from "react";

import { PageTransition } from "@/components/motion/motion-primitives";

export default function CustomerTemplate({
  children,
}: {
  children: React.ReactNode;
}) {
  return <PageTransition>{children}</PageTransition>;
}
