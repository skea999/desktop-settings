#!/usr/bin/env node
// Render deterministic third-party license notices from `cargo metadata` JSON.
// Reads each package's extracted source directory (or its .crate archive when
// the source directory is absent) to include full license/copyright texts.
// Usage: cargo metadata --locked --format-version 1 | \
//          node scripts/render-third-party-notices.js <output.md>
const crypto = require("node:crypto");
const fs = require("node:fs");
const path = require("node:path");
const zlib = require("node:zlib");

const [outputPath] = process.argv.slice(2);
if (!outputPath) {
  console.error("usage: render-third-party-notices.js <output.md>");
  process.exit(2);
}

// Official SPDX license-list-data texts used only when a crate ships no
// license file and declares a recognized simple SPDX expression. Copyright
// placeholders are standard SPDX text; no copyright holder is invented.
const STANDARD_LICENSE_FALLBACK_TEXTS = Object.freeze({
  "Apache-2.0": `Apache License
Version 2.0, January 2004
http://www.apache.org/licenses/

TERMS AND CONDITIONS FOR USE, REPRODUCTION, AND DISTRIBUTION

1. Definitions.

"License" shall mean the terms and conditions for use, reproduction, and distribution as defined by Sections 1 through 9 of this document.

"Licensor" shall mean the copyright owner or entity authorized by the copyright owner that is granting the License.

"Legal Entity" shall mean the union of the acting entity and all other entities that control, are controlled by, or are under common control with that entity. For the purposes of this definition, "control" means (i) the power, direct or indirect, to cause the direction or management of such entity, whether by contract or otherwise, or (ii) ownership of fifty percent (50%) or more of the outstanding shares, or (iii) beneficial ownership of such entity.

"You" (or "Your") shall mean an individual or Legal Entity exercising permissions granted by this License.

"Source" form shall mean the preferred form for making modifications, including but not limited to software source code, documentation source, and configuration files.

"Object" form shall mean any form resulting from mechanical transformation or translation of a Source form, including but not limited to compiled object code, generated documentation, and conversions to other media types.

"Work" shall mean the work of authorship, whether in Source or Object form, made available under the License, as indicated by a copyright notice that is included in or attached to the work (an example is provided in the Appendix below).

"Derivative Works" shall mean any work, whether in Source or Object form, that is based on (or derived from) the Work and for which the editorial revisions, annotations, elaborations, or other modifications represent, as a whole, an original work of authorship. For the purposes of this License, Derivative Works shall not include works that remain separable from, or merely link (or bind by name) to the interfaces of, the Work and Derivative Works thereof.

"Contribution" shall mean any work of authorship, including the original version of the Work and any modifications or additions to that Work or Derivative Works thereof, that is intentionally submitted to Licensor for inclusion in the Work by the copyright owner or by an individual or Legal Entity authorized to submit on behalf of the copyright owner. For the purposes of this definition, "submitted" means any form of electronic, verbal, or written communication sent to the Licensor or its representatives, including but not limited to communication on electronic mailing lists, source code control systems, and issue tracking systems that are managed by, or on behalf of, the Licensor for the purpose of discussing and improving the Work, but excluding communication that is conspicuously marked or otherwise designated in writing by the copyright owner as "Not a Contribution."

"Contributor" shall mean Licensor and any individual or Legal Entity on behalf of whom a Contribution has been received by Licensor and subsequently incorporated within the Work.

2. Grant of Copyright License. Subject to the terms and conditions of this License, each Contributor hereby grants to You a perpetual, worldwide, non-exclusive, no-charge, royalty-free, irrevocable copyright license to reproduce, prepare Derivative Works of, publicly display, publicly perform, sublicense, and distribute the Work and such Derivative Works in Source or Object form.

3. Grant of Patent License. Subject to the terms and conditions of this License, each Contributor hereby grants to You a perpetual, worldwide, non-exclusive, no-charge, royalty-free, irrevocable (except as stated in this section) patent license to make, have made, use, offer to sell, sell, import, and otherwise transfer the Work, where such license applies only to those patent claims licensable by such Contributor that are necessarily infringed by their Contribution(s) alone or by combination of their Contribution(s) with the Work to which such Contribution(s) was submitted. If You institute patent litigation against any entity (including a cross-claim or counterclaim in a lawsuit) alleging that the Work or a Contribution incorporated within the Work constitutes direct or contributory patent infringement, then any patent licenses granted to You under this License for that Work shall terminate as of the date such litigation is filed.

4. Redistribution. You may reproduce and distribute copies of the Work or Derivative Works thereof in any medium, with or without modifications, and in Source or Object form, provided that You meet the following conditions:

     (a) You must give any other recipients of the Work or Derivative Works a copy of this License; and

     (b) You must cause any modified files to carry prominent notices stating that You changed the files; and

     (c) You must retain, in the Source form of any Derivative Works that You distribute, all copyright, patent, trademark, and attribution notices from the Source form of the Work, excluding those notices that do not pertain to any part of the Derivative Works; and

     (d) If the Work includes a "NOTICE" text file as part of its distribution, then any Derivative Works that You distribute must include a readable copy of the attribution notices contained within such NOTICE file, excluding those notices that do not pertain to any part of the Derivative Works, in at least one of the following places: within a NOTICE text file distributed as part of the Derivative Works; within the Source form or documentation, if provided along with the Derivative Works; or, within a display generated by the Derivative Works, if and wherever such third-party notices normally appear. The contents of the NOTICE file are for informational purposes only and do not modify the License. You may add Your own attribution notices within Derivative Works that You distribute, alongside or as an addendum to the NOTICE text from the Work, provided that such additional attribution notices cannot be construed as modifying the License.

     You may add Your own copyright statement to Your modifications and may provide additional or different license terms and conditions for use, reproduction, or distribution of Your modifications, or for any such Derivative Works as a whole, provided Your use, reproduction, and distribution of the Work otherwise complies with the conditions stated in this License.

5. Submission of Contributions. Unless You explicitly state otherwise, any Contribution intentionally submitted for inclusion in the Work by You to the Licensor shall be under the terms and conditions of this License, without any additional terms or conditions. Notwithstanding the above, nothing herein shall supersede or modify the terms of any separate license agreement you may have executed with Licensor regarding such Contributions.

6. Trademarks. This License does not grant permission to use the trade names, trademarks, service marks, or product names of the Licensor, except as required for reasonable and customary use in describing the origin of the Work and reproducing the content of the NOTICE file.

7. Disclaimer of Warranty. Unless required by applicable law or agreed to in writing, Licensor provides the Work (and each Contributor provides its Contributions) on an "AS IS" BASIS, WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied, including, without limitation, any warranties or conditions of TITLE, NON-INFRINGEMENT, MERCHANTABILITY, or FITNESS FOR A PARTICULAR PURPOSE. You are solely responsible for determining the appropriateness of using or redistributing the Work and assume any risks associated with Your exercise of permissions under this License.

8. Limitation of Liability. In no event and under no legal theory, whether in tort (including negligence), contract, or otherwise, unless required by applicable law (such as deliberate and grossly negligent acts) or agreed to in writing, shall any Contributor be liable to You for damages, including any direct, indirect, special, incidental, or consequential damages of any character arising as a result of this License or out of the use or inability to use the Work (including but not limited to damages for loss of goodwill, work stoppage, computer failure or malfunction, or any and all other commercial damages or losses), even if such Contributor has been advised of the possibility of such damages.

9. Accepting Warranty or Additional Liability. While redistributing the Work or Derivative Works thereof, You may choose to offer, and charge a fee for, acceptance of support, warranty, indemnity, or other liability obligations and/or rights consistent with this License. However, in accepting such obligations, You may act only on Your own behalf and on Your sole responsibility, not on behalf of any other Contributor, and only if You agree to indemnify, defend, and hold each Contributor harmless for any liability incurred by, or claims asserted against, such Contributor by reason of your accepting any such warranty or additional liability.

END OF TERMS AND CONDITIONS

APPENDIX: How to apply the Apache License to your work.

To apply the Apache License to your work, attach the following boilerplate notice, with the fields enclosed by brackets "[]" replaced with your own identifying information. (Don't include the brackets!)  The text should be enclosed in the appropriate comment syntax for the file format. We also recommend that a file or class name and description of purpose be included on the same "printed page" as the copyright notice for easier identification within third-party archives.

Copyright [yyyy] [name of copyright owner]

Licensed under the Apache License, Version 2.0 (the "License");
you may not use this file except in compliance with the License.
You may obtain a copy of the License at

http://www.apache.org/licenses/LICENSE-2.0

Unless required by applicable law or agreed to in writing, software
distributed under the License is distributed on an "AS IS" BASIS,
WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
See the License for the specific language governing permissions and
limitations under the License.
`,
  "BSD-2-Clause": `Copyright (c) <year> <owner>

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
`,
  "BSD-3-Clause": `Copyright (c) <year> <owner>.

Redistribution and use in source and binary forms, with or without modification, are permitted provided that the following conditions are met:

1. Redistributions of source code must retain the above copyright notice, this list of conditions and the following disclaimer.

2. Redistributions in binary form must reproduce the above copyright notice, this list of conditions and the following disclaimer in the documentation and/or other materials provided with the distribution.

3. Neither the name of the copyright holder nor the names of its contributors may be used to endorse or promote products derived from this software without specific prior written permission.

THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS" AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY, OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.
`,
  "BSL-1.0": `Boost Software License - Version 1.0 - August 17th, 2003

Permission is hereby granted, free of charge, to any person or organization obtaining a copy of the software and accompanying documentation covered by this license (the "Software") to use, reproduce, display, distribute, execute, and transmit the Software, and to prepare derivative works of the Software, and to permit third-parties to whom the Software is furnished to do so, all subject to the following:

The copyright notices in the Software and this entire statement, including the above license grant, this restriction and the following disclaimer, must be included in all copies of the Software, in whole or in part, and all derivative works of the Software, unless such copies or derivative works are solely in the form of machine-executable object code generated by a source language processor.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE, TITLE AND NON-INFRINGEMENT. IN NO EVENT SHALL THE COPYRIGHT HOLDERS OR ANYONE DISTRIBUTING THE SOFTWARE BE LIABLE FOR ANY DAMAGES OR OTHER LIABILITY, WHETHER IN CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.
`,
  "CC0-1.0": `Creative Commons Legal Code

CC0 1.0 Universal

    CREATIVE COMMONS CORPORATION IS NOT A LAW FIRM AND DOES NOT PROVIDE
    LEGAL SERVICES. DISTRIBUTION OF THIS DOCUMENT DOES NOT CREATE AN
    ATTORNEY-CLIENT RELATIONSHIP. CREATIVE COMMONS PROVIDES THIS
    INFORMATION ON AN "AS-IS" BASIS. CREATIVE COMMONS MAKES NO WARRANTIES
    REGARDING THE USE OF THIS DOCUMENT OR THE INFORMATION OR WORKS
    PROVIDED HEREUNDER, AND DISCLAIMS LIABILITY FOR DAMAGES RESULTING FROM
    THE USE OF THIS DOCUMENT OR THE INFORMATION OR WORKS PROVIDED
    HEREUNDER.

Statement of Purpose

The laws of most jurisdictions throughout the world automatically confer
exclusive Copyright and Related Rights (defined below) upon the creator
and subsequent owner(s) (each and all, an "owner") of an original work of
authorship and/or a database (each, a "Work").

Certain owners wish to permanently relinquish those rights to a Work for
the purpose of contributing to a commons of creative, cultural and
scientific works ("Commons") that the public can reliably and without fear
of later claims of infringement build upon, modify, incorporate in other
works, reuse and redistribute as freely as possible in any form whatsoever
and for any purposes, including without limitation commercial purposes.
These owners may contribute to the Commons to promote the ideal of a free
culture and the further production of creative, cultural and scientific
works, or to gain reputation or greater distribution for their Work in
part through the use and efforts of others.

For these and/or other purposes and motivations, and without any
expectation of additional consideration or compensation, the person
associating CC0 with a Work (the "Affirmer"), to the extent that he or she
is an owner of Copyright and Related Rights in the Work, voluntarily
elects to apply CC0 to the Work and publicly distribute the Work under its
terms, with knowledge of his or her Copyright and Related Rights in the
Work and the meaning and intended legal effect of CC0 on those rights.

1. Copyright and Related Rights. A Work made available under CC0 may be
protected by copyright and related or neighboring rights ("Copyright and
Related Rights"). Copyright and Related Rights include, but are not
limited to, the following:

  i. the right to reproduce, adapt, distribute, perform, display,
     communicate, and translate a Work;
 ii. moral rights retained by the original author(s) and/or performer(s);
iii. publicity and privacy rights pertaining to a person's image or
     likeness depicted in a Work;
 iv. rights protecting against unfair competition in regards to a Work,
     subject to the limitations in paragraph 4(a), below;
  v. rights protecting the extraction, dissemination, use and reuse of data
     in a Work;
 vi. database rights (such as those arising under Directive 96/9/EC of the
     European Parliament and of the Council of 11 March 1996 on the legal
     protection of databases, and under any national implementation
     thereof, including any amended or successor version of such
     directive); and
vii. other similar, equivalent or corresponding rights throughout the
     world based on applicable law or treaty, and any national
     implementations thereof.

2. Waiver. To the greatest extent permitted by, but not in contravention
of, applicable law, Affirmer hereby overtly, fully, permanently,
irrevocably and unconditionally waives, abandons, and surrenders all of
Affirmer's Copyright and Related Rights and associated claims and causes
of action, whether now known or unknown (including existing as well as
future claims and causes of action), in the Work (i) in all territories
worldwide, (ii) for the maximum duration provided by applicable law or
treaty (including future time extensions), (iii) in any current or future
medium and for any number of copies, and (iv) for any purpose whatsoever,
including without limitation commercial, advertising or promotional
purposes (the "Waiver"). Affirmer makes the Waiver for the benefit of each
member of the public at large and to the detriment of Affirmer's heirs and
successors, fully intending that such Waiver shall not be subject to
revocation, rescission, cancellation, termination, or any other legal or
equitable action to disrupt the quiet enjoyment of the Work by the public
as contemplated by Affirmer's express Statement of Purpose.

3. Public License Fallback. Should any part of the Waiver for any reason
be judged legally invalid or ineffective under applicable law, then the
Waiver shall be preserved to the maximum extent permitted taking into
account Affirmer's express Statement of Purpose. In addition, to the
extent the Waiver is so judged Affirmer hereby grants to each affected
person a royalty-free, non transferable, non sublicensable, non exclusive,
irrevocable and unconditional license to exercise Affirmer's Copyright and
Related Rights in the Work (i) in all territories worldwide, (ii) for the
maximum duration provided by applicable law or treaty (including future
time extensions), (iii) in any current or future medium and for any number
of copies, and (iv) for any purpose whatsoever, including without
limitation commercial, advertising or promotional purposes (the
"License"). The License shall be deemed effective as of the date CC0 was
applied by Affirmer to the Work. Should any part of the License for any
reason be judged legally invalid or ineffective under applicable law, such
partial invalidity or ineffectiveness shall not invalidate the remainder
of the License, and in such case Affirmer hereby affirms that he or she
will not (i) exercise any of his or her remaining Copyright and Related
Rights in the Work or (ii) assert any associated claims and causes of
action with respect to the Work, in either case contrary to Affirmer's
express Statement of Purpose.

4. Limitations and Disclaimers.

 a. No trademark or patent rights held by Affirmer are waived, abandoned,
    surrendered, licensed or otherwise affected by this document.
 b. Affirmer offers the Work as-is and makes no representations or
    warranties of any kind concerning the Work, express, implied,
    statutory or otherwise, including without limitation warranties of
    title, merchantability, fitness for a particular purpose, non
    infringement, or the absence of latent or other defects, accuracy, or
    the present or absence of errors, whether or not discoverable, all to
    the greatest extent permissible under applicable law.
 c. Affirmer disclaims responsibility for clearing rights of other persons
    that may apply to the Work or any use thereof, including without
    limitation any person's Copyright and Related Rights in the Work.
    Further, Affirmer disclaims responsibility for obtaining any necessary
    consents, permissions or other rights required for any use of the
    Work.
 d. Affirmer understands and acknowledges that Creative Commons is not a
    party to this document and has no duty or obligation with respect to
    this CC0 or use of the Work.
`,
  "ISC": `ISC License

Copyright <year> <owner>

Permission to use, copy, modify, and/or distribute this software for any purpose with or without fee is hereby granted, provided that the above copyright notice and this permission notice appear in all copies.

THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.
`,
  "MIT": `MIT License

Copyright (c) <year> <copyright holders>

Permission is hereby granted, free of charge, to any person obtaining a copy of this software and
associated documentation files (the "Software"), to deal in the Software without restriction, including
without limitation the rights to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial
portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT
LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO
EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER
IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE
USE OR OTHER DEALINGS IN THE SOFTWARE.
`,
  "Unlicense": `This is free and unencumbered software released into the public domain.

Anyone is free to copy, modify, publish, use, compile, sell, or distribute this software, either in source code form or as a compiled binary, for any purpose, commercial or non-commercial, and by any means.

In jurisdictions that recognize copyright laws, the author or authors of this software dedicate any and all copyright interest in the software to the public domain. We make this dedication for the benefit of the public at large and to the detriment of our heirs and
successors. We intend this dedication to be an overt act of relinquishment in perpetuity of all present and future rights to this software under copyright law.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

For more information, please refer to <http://unlicense.org/>
`,
  "Unicode-3.0": `UNICODE LICENSE V3

COPYRIGHT AND PERMISSION NOTICE

Copyright © 1991-2023 Unicode, Inc.

NOTICE TO USER: Carefully read the following legal agreement. BY
DOWNLOADING, INSTALLING, COPYING OR OTHERWISE USING DATA FILES, AND/OR
SOFTWARE, YOU UNEQUIVOCALLY ACCEPT, AND AGREE TO BE BOUND BY, ALL OF THE
TERMS AND CONDITIONS OF THIS AGREEMENT. IF YOU DO NOT AGREE, DO NOT
DOWNLOAD, INSTALL, COPY, DISTRIBUTE OR USE THE DATA FILES OR SOFTWARE.

Permission is hereby granted, free of charge, to any person obtaining a
copy of data files and any associated documentation (the "Data Files") or
software and any associated documentation (the "Software") to deal in the
Data Files or Software without restriction, including without limitation
the rights to use, copy, modify, merge, publish, distribute, and/or sell
copies of the Data Files or Software, and to permit persons to whom the
Data Files or Software are furnished to do so, provided that either (a)
this copyright and permission notice appear with all copies of the Data
Files or Software, or (b) this copyright and permission notice appear in
associated Documentation.

THE DATA FILES AND SOFTWARE ARE PROVIDED "AS IS", WITHOUT WARRANTY OF ANY
KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT OF
THIRD PARTY RIGHTS.

IN NO EVENT SHALL THE COPYRIGHT HOLDER OR HOLDERS INCLUDED IN THIS NOTICE
BE LIABLE FOR ANY CLAIM, OR ANY SPECIAL INDIRECT OR CONSEQUENTIAL DAMAGES,
OR ANY DAMAGES WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS,
WHETHER IN AN ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION,
ARISING OUT OF OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THE DATA
FILES OR SOFTWARE.

Except as contained in this notice, the name of a copyright holder shall
not be used in advertising or otherwise to promote the sale, use or other
dealings in these Data Files or Software without prior written
authorization of the copyright holder.
`,
  "Zlib": `zlib License

This software is provided 'as-is', without any express or implied warranty.  In no event will the authors be held liable for any damages arising from the use of this software.

Permission is granted to anyone to use this software for any purpose, including commercial applications, and to alter it and redistribute it freely, subject to the following restrictions:

     1. The origin of this software must not be misrepresented; you must not claim that you wrote the original software. If you use this software in a product, an acknowledgment in the product documentation would be appreciated but is not required.

     2. Altered source versions must be plainly marked as such, and must not be misrepresented as being the original software.

     3. This notice may not be removed or altered from any source distribution.
`,
});

const SUPPORTED_FALLBACK_LICENSES = Object.keys(STANDARD_LICENSE_FALLBACK_TEXTS).sort(cmp);
const LICENSE_FILE_RE =
  /^(licen[cs]e|copying|notice|copyright|authors?|patents?|unlicense)(?:[._-].*)?$/i;
const CODE_SUFFIX_RE =
  /\.(?:rs|c|cc|cpp|cxx|h|hh|hpp|py|js|mjs|cjs|ts|tsx|jsx|go|java|kt|rb|sh|bash|zsh|toml|json|jsonc|ya?ml|lock|xml|css|swift|o|a|so|dll|dylib)$/i;
const LICENSE_DIR_RE = /^(?:licenses?|legal)$/i;

function cmp(a, b) {
  return a < b ? -1 : a > b ? 1 : 0;
}

function clean(value) {
  return (
    String(value ?? "-")
      .replace(/\r?\n/g, " ")
      .replace(/\|/g, "\\|")
      .replace(/\s+/g, " ")
      .trim() || "-"
  );
}

function isLicenseFileName(name) {
  return LICENSE_FILE_RE.test(name) && !CODE_SUFFIX_RE.test(name);
}

function isLicenseDirFile(name) {
  if (/^readme(?:[._-].*)?$/i.test(name) || CODE_SUFFIX_RE.test(name)) {
    return false;
  }
  return (
    isLicenseFileName(name) ||
    /^[A-Za-z0-9][A-Za-z0-9.+-]*\.(?:txt|md|rst)$/i.test(name)
  );
}

function normalizeLicenseFileField(value) {
  if (typeof value !== "string" || !value.trim()) return null;
  const normalized = value.replace(/\\/g, "/").replace(/^\.\//, "");
  if (normalized.startsWith("/") || normalized.split("/").includes("..")) {
    return null;
  }
  return normalized;
}

function isSafeRelativePath(rel) {
  return (
    typeof rel === "string" &&
    rel.length > 0 &&
    !rel.startsWith("/") &&
    !rel.split("/").includes("..")
  );
}

function normalizeLicenseText(text) {
  const normalized = text
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .replace(/[ \t]+$/gm, "")
    .replace(/^\n+/, "")
    .replace(/\s+$/, "");
  return normalized ? `${normalized}\n` : "";
}

function decodeUtf8(bytes, label) {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    throw new Error(`third-party-notices: ${label} is not valid UTF-8`);
  }
}

function isDirectory(dir) {
  try {
    return fs.statSync(dir).isDirectory();
  } catch {
    return false;
  }
}

function sortedDirEntries(dir) {
  return fs
    .readdirSync(dir, { withFileTypes: true })
    .sort((a, b) => cmp(a.name, b.name));
}

function findLicenseFiles(sourceDir, licenseFileField) {
  const names = [];
  const entries = sortedDirEntries(sourceDir);
  for (const entry of entries) {
    if (entry.isFile() && isLicenseFileName(entry.name)) {
      names.push(entry.name);
    }
  }
  for (const entry of entries) {
    if (!entry.isDirectory() || !LICENSE_DIR_RE.test(entry.name)) continue;
    const subDir = path.join(sourceDir, entry.name);
    for (const child of sortedDirEntries(subDir)) {
      if (child.isFile() && isLicenseDirFile(child.name)) {
        names.push(`${entry.name}/${child.name}`);
      }
    }
  }
  const declared = normalizeLicenseFileField(licenseFileField);
  if (declared) {
    const resolved = path.resolve(sourceDir, declared);
    const root = path.resolve(sourceDir);
    if (
      resolved === root ||
      resolved.startsWith(`${root}${path.sep}`)
    ) {
      if (isFile(resolved)) names.push(declared);
    }
  }
  return Array.from(new Set(names)).sort(cmp);
}

function isFile(filePath) {
  try {
    return fs.lstatSync(filePath).isFile();
  } catch {
    return false;
  }
}

function cargoHomes() {
  const homes = [];
  if (process.env.CARGO_HOME) homes.push(process.env.CARGO_HOME);
  if (process.env.HOME) homes.push(path.join(process.env.HOME, ".cargo"));
  return Array.from(new Set(homes));
}

function cacheDirsFor(home) {
  const registryCache = path.join(home, "registry", "cache");
  if (!isDirectory(registryCache)) return [];
  return sortedDirEntries(registryCache)
    .filter((entry) => entry.isDirectory())
    .map((entry) => path.join(registryCache, entry.name));
}

function findCrateArchive(pkg) {
  const archiveName = `${pkg.name}-${pkg.version}.crate`;
  const candidates = [];
  if (typeof pkg.manifest_path === "string") {
    const manifestDir = path.dirname(pkg.manifest_path);
    const parts = manifestDir.split(path.sep);
    const registryIndex = parts.lastIndexOf("registry");
    if (
      registryIndex >= 0 &&
      parts[registryIndex + 1] === "src" &&
      parts[registryIndex + 2]
    ) {
      candidates.push(
        [
          ...parts.slice(0, registryIndex + 1),
          "cache",
          parts[registryIndex + 2],
          archiveName,
        ].join(path.sep),
      );
    }
  }
  for (const home of cargoHomes()) {
    for (const cacheDir of cacheDirsFor(home)) {
      candidates.push(path.join(cacheDir, archiveName));
    }
  }
  for (const candidate of Array.from(new Set(candidates)).sort(cmp)) {
    if (isFile(candidate)) return candidate;
  }
  return null;
}

function tarEntryPath(header) {
  let name = header
    .subarray(0, 100)
    .toString("utf8")
    .replace(/\0.*$/s, "");
  const prefix = header
    .subarray(345, 500)
    .toString("utf8")
    .replace(/\0.*$/s, "");
  if (prefix) name = `${prefix}/${name}`;
  return name;
}

function readTarEntries(tarBuffer) {
  const entries = [];
  let offset = 0;
  let pendingPath = null;
  let gnuLongName = null;
  while (offset + 512 <= tarBuffer.length) {
    const header = tarBuffer.subarray(offset, offset + 512);
    if (header.every((byte) => byte === 0)) break;
    const rawName = tarEntryPath(header);
    const sizeText = header
      .subarray(124, 136)
      .toString("ascii")
      .replace(/\0.*$/s, "")
      .trim();
    const size = sizeText ? Number.parseInt(sizeText, 8) : 0;
    if (!Number.isSafeInteger(size) || size < 0) {
      throw new Error("invalid tar entry size in crate archive");
    }
    const typeFlag = String.fromCharCode(header[156] || 48);
    const dataStart = offset + 512;
    const dataEnd = dataStart + size;
    if (dataEnd > tarBuffer.length) {
      throw new Error("truncated tar entry in crate archive");
    }
    const data = tarBuffer.subarray(dataStart, dataEnd);
    if (typeFlag === "x") {
      for (const record of data.toString("utf8").split("\n")) {
        const match = record.match(/^\d+ path=(.*)$/);
        if (match) pendingPath = match[1];
      }
    } else if (typeFlag === "L") {
      gnuLongName = data.toString("utf8").replace(/\0.*$/s, "");
    } else if (typeFlag !== "g") {
      const entryPath = pendingPath || gnuLongName || rawName;
      pendingPath = null;
      gnuLongName = null;
      if (typeFlag === "0" || typeFlag === "\0" || typeFlag === "7") {
        entries.push({ name: entryPath, data });
      }
    }
    offset = dataStart + Math.ceil(size / 512) * 512;
  }
  return entries;
}

function archiveLicenseFiles(archivePath, pkg, licenseFileField) {
  let tarBuffer;
  try {
    tarBuffer = zlib.gunzipSync(fs.readFileSync(archivePath));
  } catch (error) {
    throw new Error(
      `third-party-notices: cannot read crate archive for ${pkg.name} ${pkg.version}: ${error.message}`,
    );
  }
  const archiveRoot = `${pkg.name}-${pkg.version}/`;
  const declared = normalizeLicenseFileField(licenseFileField);
  const files = [];
  for (const entry of readTarEntries(tarBuffer)) {
    if (!entry.name.startsWith(archiveRoot)) continue;
    const rel = entry.name.slice(archiveRoot.length);
    if (!isSafeRelativePath(rel)) continue;
    const parts = rel.split("/");
    const selected =
      (parts.length === 1 && isLicenseFileName(parts[0])) ||
      (parts.length === 2 &&
        LICENSE_DIR_RE.test(parts[0]) &&
        isLicenseDirFile(parts[1])) ||
      (declared !== null && rel === declared);
    if (!selected) continue;
    files.push({
      name: rel,
      text: decodeUtf8(
        entry.data,
        `license file ${pkg.name} ${pkg.version} ${rel}`,
      ),
    });
  }
  return files.sort((a, b) => cmp(a.name, b.name));
}

function parseSpdxLicenseIds(expression) {
  if (typeof expression !== "string" || !expression.trim()) {
    return { error: "missing license expression" };
  }
  if (/\bWITH\b/i.test(expression)) {
    return { error: "WITH exception clauses are not supported" };
  }
  const tokens = expression.match(/[A-Za-z0-9][A-Za-z0-9.+-]*/g) || [];
  const ids = [];
  for (const token of tokens) {
    if (/^(?:OR|AND)$/i.test(token)) continue;
    ids.push(token);
  }
  if (ids.length === 0) return { error: "no license identifiers found" };
  return { ids: Array.from(new Set(ids)).sort(cmp) };
}

function sourceSortKey(source) {
  return [
    source.name,
    source.version,
    source.fallbackId ? "0" : "1",
    source.file,
    source.fallbackId || "",
  ].join("\0");
}

function formatSource(source) {
  if (source.fallbackId) {
    return `- \`${clean(source.name)} ${clean(source.version)}\`: built-in SPDX standard text for \`${clean(source.fallbackId)}\` (crate ships no license file)`;
  }
  return `- \`${clean(source.name)} ${clean(source.version)}\`: \`${clean(source.file)}\``;
}

function fenceFor(text) {
  const runs = text.match(/`+/g) || [];
  const longest = runs.reduce((max, run) => Math.max(max, run.length), 0);
  return "`".repeat(Math.max(4, longest + 1));
}

const raw = fs.readFileSync(0, "utf8");
let metadata;
try {
  metadata = JSON.parse(raw);
} catch (error) {
  console.error(
    `render-third-party-notices: invalid cargo metadata JSON: ${error.message}`,
  );
  process.exit(1);
}

const packages = (metadata.packages || [])
  .filter((pkg) => pkg.source)
  .sort((a, b) => {
    const ka = `${a.name}\0${a.version}\0${a.source}`;
    const kb = `${b.name}\0${b.version}\0${b.source}`;
    return cmp(ka, kb);
  });

const entriesByHash = new Map();
const fallbackPackages = [];
let packagesWithFiles = 0;
let packagesWithFallback = 0;

function addLicenseText(text, source) {
  const key = sourceSortKey(source);
  const sha256 = crypto
    .createHash("sha256")
    .update(text, "utf8")
    .digest("hex");
  let entry = entriesByHash.get(sha256);
  if (!entry) {
    entry = { sha256, text, sources: new Map(), fallbackIds: new Set() };
    entriesByHash.set(sha256, entry);
  }
  if (!entry.sources.has(key)) entry.sources.set(key, source);
  if (source.fallbackId) entry.fallbackIds.add(source.fallbackId);
}

for (const pkg of packages) {
  if (typeof pkg.manifest_path !== "string" || !pkg.manifest_path) {
    throw new Error(
      `third-party-notices: package ${pkg.name} ${pkg.version} has no manifest_path`,
    );
  }
  const manifestDir = path.dirname(pkg.manifest_path);
  let files = [];
  if (isDirectory(manifestDir)) {
    const fileNames = findLicenseFiles(manifestDir, pkg.license_file);
    files = fileNames.map((name) => ({
      name,
      text: decodeUtf8(
        fs.readFileSync(path.join(manifestDir, name)),
        `license file ${pkg.name} ${pkg.version} ${name}`,
      ),
    }));
  } else {
    const archive = findCrateArchive(pkg);
    if (!archive) {
      const homes = cargoHomes();
      const searched = homes.length > 0 ? homes.join(", ") : "(no CARGO_HOME/HOME)";
      throw new Error(
        `third-party-notices: missing Cargo registry source for ${pkg.name} ${pkg.version}: ${manifestDir} is not a directory and no ${pkg.name}-${pkg.version}.crate archive was found under registry/cache for ${searched}; run cargo fetch/build before generating notices`,
      );
    }
    files = archiveLicenseFiles(archive, pkg, pkg.license_file);
  }

  if (files.length > 0) {
    packagesWithFiles += 1;
    for (const file of files) {
      const normalized = normalizeLicenseText(file.text);
      if (!normalized) {
        throw new Error(
          `third-party-notices: license file ${pkg.name} ${pkg.version} ${file.name} is empty after normalization`,
        );
      }
      addLicenseText(normalized, {
        name: pkg.name,
        version: pkg.version,
        file: file.name,
        fallbackId: null,
      });
    }
    continue;
  }

  packagesWithFallback += 1;
  const expression = pkg.license || "";
  const parsed = parseSpdxLicenseIds(expression);
  if (parsed.error) {
    throw new Error(
      `third-party-notices: ${pkg.name} ${pkg.version} ships no license file and license expression "${expression || "(none)"}" cannot use built-in SPDX fallback: ${parsed.error}; supported fallback licenses: ${SUPPORTED_FALLBACK_LICENSES.join(", ")}`,
    );
  }
  const unsupported = parsed.ids.filter(
    (id) => !Object.prototype.hasOwnProperty.call(STANDARD_LICENSE_FALLBACK_TEXTS, id),
  );
  if (unsupported.length > 0) {
    throw new Error(
      `third-party-notices: ${pkg.name} ${pkg.version} ships no license file and license expression "${expression}" has no built-in SPDX standard text for: ${unsupported.join(", ")}; supported fallback licenses: ${SUPPORTED_FALLBACK_LICENSES.join(", ")}`,
    );
  }
  fallbackPackages.push({
    name: pkg.name,
    version: pkg.version,
    expression,
    ids: parsed.ids,
  });
  for (const id of parsed.ids) {
    const normalized = normalizeLicenseText(
      STANDARD_LICENSE_FALLBACK_TEXTS[id],
    );
    if (!normalized) {
      throw new Error(
        `third-party-notices: built-in SPDX standard text for ${id} is empty`,
      );
    }
    addLicenseText(normalized, {
      name: pkg.name,
      version: pkg.version,
      file: `built-in SPDX standard text for ${id}`,
      fallbackId: id,
    });
  }
}

if (packagesWithFiles + packagesWithFallback !== packages.length) {
  throw new Error(
    `third-party-notices: notice audit mismatch: ${packagesWithFiles} with files + ${packagesWithFallback} fallback != ${packages.length} packages`,
  );
}

const entries = Array.from(entriesByHash.values()).map((entry) => ({
  ...entry,
  sourceList: Array.from(entry.sources.values()).sort((a, b) =>
    cmp(sourceSortKey(a), sourceSortKey(b)),
  ),
  fallbackIdList: Array.from(entry.fallbackIds).sort(cmp),
}));
entries.sort((a, b) => {
  const first = cmp(
    sourceSortKey(a.sourceList[0]),
    sourceSortKey(b.sourceList[0]),
  );
  return first !== 0 ? first : cmp(a.sha256, b.sha256);
});

const totalLicenseTextBytes = entries.reduce(
  (total, entry) => total + Buffer.byteLength(entry.text, "utf8"),
  0,
);

const lines = [
  "# Third-party notices",
  "",
  "Generated deterministically from the locked Cargo metadata and local crate",
  "sources for desktop-settings. Every dependency package from Cargo.lock is",
  "listed with its license expression, author/copyright metadata, repository, and",
  "full license text files. Identical normalized license texts are deduplicated by",
  "SHA-256 and attributed to their source crates. Crates that ship no license file",
  "use the built-in SPDX standard text for their license expression; no copyright",
  "holder is invented. Workspace crates are first-party (GPL-3.0-or-later, with the",
  "separate GPL-3.0-only `stasis-validate`/`greetd-validate` binaries;",
  "`raffi-validate` embeds",
  "Raffi's Apache-2.0 JSON schema); upstream-derived components are",
  "attributed in NOTICE and UPSTREAM.toml. License expression allowlisting is",
  "enforced by `cargo deny check licenses`.",
  "",
  "## Summary",
  "",
  `- Third-party packages: ${packages.length}`,
  `- Packages with shipped license files: ${packagesWithFiles}`,
  `- Packages using standard SPDX fallback text: ${packagesWithFallback}`,
  `- Unique license texts: ${entries.length}`,
  `- Total license text bytes: ${totalLicenseTextBytes}`,
  "",
  "## Package index",
  "",
  "| Crate | Version | License | Copyright | Repository |",
  "|-------|---------|---------|-----------|------------|",
];

for (const pkg of packages) {
  const license =
    pkg.license ||
    (pkg.license_file ? `see ${pkg.license_file}` : "see crate metadata");
  const authors =
    Array.isArray(pkg.authors) && pkg.authors.length > 0
      ? pkg.authors.join("; ")
      : "-";
  lines.push(
    `| ${clean(pkg.name)} | ${clean(pkg.version)} | ${clean(license)} | ${clean(authors)} | ${clean(pkg.repository)} |`,
  );
}

lines.push(
  "",
  "## Standard license fallbacks",
  "",
  "These packages ship no license file in their crate source. Their entries in",
  "the license texts section include the built-in SPDX standard text for each",
  "listed license identifier; the package's own license expression and author",
  "metadata above remain authoritative.",
  "",
  "| Crate | Version | License expression | Fallback license texts |",
  "|-------|---------|--------------------|------------------------|",
);

for (const pkg of fallbackPackages) {
  lines.push(
    `| ${clean(pkg.name)} | ${clean(pkg.version)} | ${clean(pkg.expression)} | ${clean(pkg.ids.join(", "))} |`,
  );
}

lines.push(
  "",
  "## License texts",
  "",
  "Each unique normalized license text is listed once under its SHA-256. The",
  "source list names every package and shipped license file, or marks the",
  "built-in SPDX fallback used when a package ships no license file.",
  "",
);

for (const entry of entries) {
  lines.push(`### License text \`sha256:${entry.sha256}\``, "");
  if (entry.fallbackIdList.length > 0) {
    lines.push(
      `- Standard SPDX fallback: ${entry.fallbackIdList.map((id) => `\`${id}\``).join(", ")}`,
    );
  }
  lines.push(
    "Source crates:",
    ...entry.sourceList.map(formatSource),
    "",
  );
  const fence = fenceFor(entry.text);
  lines.push(
    `${fence}text`,
    entry.text.replace(/\n$/, ""),
    fence,
    "",
  );
}

fs.writeFileSync(outputPath, `${lines.join("\n")}\n`);
