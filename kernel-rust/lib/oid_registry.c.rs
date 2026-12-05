// SPDX-License-Identifier: GPL-2.0-or-later
//! ASN.1 Object identifier (OID) registry
//!
//! Copyright (C) 2012 Red Hat, Inc. All Rights Reserved.
//! Written by David Howells (dhowells@redhat.com)
//!
//! Pure-Rust migration of `lib/oid_registry.c`.
//!
//! Notes:
//! - The C original includes generated `oid_registry_data.c`. This migration
//!   embeds the OID content bytes derived from `include/linux/oid_registry.h`
//!   and builds the search index/data tables at compile time with the same
//!   hash and ordering rules as the C implementation.
//! - No C fallback/shim/delegation is used.
//! - The enum-value constants are kept complete to mirror the C header even
//!   when this file does not reference every one of them.

#![allow(dead_code)]

use core::ffi;
use core::ptr;
use kernel::prelude::*;

/// OID registry identifier, matching `enum OID` in the C header.
#[allow(non_camel_case_types)]
pub type OID = ffi::c_int;

/* OID enum values (must match include/linux/oid_registry.h exactly). */
#[allow(non_upper_case_globals)]
const OID_id_dsa_with_sha1: OID = 0;
#[allow(non_upper_case_globals)]
const OID_id_dsa: OID = 1;
#[allow(non_upper_case_globals)]
const OID_id_ecPublicKey: OID = 2;
#[allow(non_upper_case_globals)]
const OID_id_prime192v1: OID = 3;
#[allow(non_upper_case_globals)]
const OID_id_prime256v1: OID = 4;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha1: OID = 5;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha224: OID = 6;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha256: OID = 7;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha384: OID = 8;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha512: OID = 9;

/* PKCS#1 {iso(1) member-body(2) us(840) rsadsi(113549) pkcs(1) pkcs-1(1)} */
#[allow(non_upper_case_globals)]
const OID_rsaEncryption: OID = 10;
#[allow(non_upper_case_globals)]
const OID_sha1WithRSAEncryption: OID = 11;
#[allow(non_upper_case_globals)]
const OID_sha256WithRSAEncryption: OID = 12;
#[allow(non_upper_case_globals)]
const OID_sha384WithRSAEncryption: OID = 13;
#[allow(non_upper_case_globals)]
const OID_sha512WithRSAEncryption: OID = 14;
#[allow(non_upper_case_globals)]
const OID_sha224WithRSAEncryption: OID = 15;
/* PKCS#7 {iso(1) member-body(2) us(840) rsadsi(113549) pkcs(1) pkcs-7(7)} */
#[allow(non_upper_case_globals)]
const OID_data: OID = 16;
#[allow(non_upper_case_globals)]
const OID_signed_data: OID = 17;
/* PKCS#9 {iso(1) member-body(2) us(840) rsadsi(113549) pkcs(1) pkcs-9(9)} */
#[allow(non_upper_case_globals)]
const OID_email_address: OID = 18;
#[allow(non_upper_case_globals)]
const OID_contentType: OID = 19;
#[allow(non_upper_case_globals)]
const OID_messageDigest: OID = 20;
#[allow(non_upper_case_globals)]
const OID_signingTime: OID = 21;
#[allow(non_upper_case_globals)]
const OID_smimeCapabilites: OID = 22;
#[allow(non_upper_case_globals)]
const OID_smimeAuthenticatedAttrs: OID = 23;

#[allow(non_upper_case_globals)]
const OID_mskrb5: OID = 24;
#[allow(non_upper_case_globals)]
const OID_krb5: OID = 25;
#[allow(non_upper_case_globals)]
const OID_krb5u2u: OID = 26;

/* Microsoft Authenticode & Software Publishing */
#[allow(non_upper_case_globals)]
const OID_msIndirectData: OID = 27;
#[allow(non_upper_case_globals)]
const OID_msStatementType: OID = 28;
#[allow(non_upper_case_globals)]
const OID_msSpOpusInfo: OID = 29;
#[allow(non_upper_case_globals)]
const OID_msPeImageDataObjId: OID = 30;
#[allow(non_upper_case_globals)]
const OID_msIndividualSPKeyPurpose: OID = 31;
#[allow(non_upper_case_globals)]
const OID_msOutlookExpress: OID = 32;

#[allow(non_upper_case_globals)]
const OID_ntlmssp: OID = 33;
#[allow(non_upper_case_globals)]
const OID_negoex: OID = 34;

#[allow(non_upper_case_globals)]
const OID_spnego: OID = 35;

#[allow(non_upper_case_globals)]
const OID_IAKerb: OID = 36;
#[allow(non_upper_case_globals)]
const OID_PKU2U: OID = 37;
#[allow(non_upper_case_globals)]
const OID_Scram: OID = 38;
#[allow(non_upper_case_globals)]
const OID_certAuthInfoAccess: OID = 39;
#[allow(non_upper_case_globals)]
const OID_sha1: OID = 40;
#[allow(non_upper_case_globals)]
const OID_id_ansip384r1: OID = 41;
#[allow(non_upper_case_globals)]
const OID_id_ansip521r1: OID = 42;
#[allow(non_upper_case_globals)]
const OID_sha256: OID = 43;
#[allow(non_upper_case_globals)]
const OID_sha384: OID = 44;
#[allow(non_upper_case_globals)]
const OID_sha512: OID = 45;
#[allow(non_upper_case_globals)]
const OID_sha224: OID = 46;

/* Distinguished Name attribute IDs [RFC 2256] */
#[allow(non_upper_case_globals)]
const OID_commonName: OID = 47;
#[allow(non_upper_case_globals)]
const OID_surname: OID = 48;
#[allow(non_upper_case_globals)]
const OID_countryName: OID = 49;
#[allow(non_upper_case_globals)]
const OID_locality: OID = 50;
#[allow(non_upper_case_globals)]
const OID_stateOrProvinceName: OID = 51;
#[allow(non_upper_case_globals)]
const OID_organizationName: OID = 52;
#[allow(non_upper_case_globals)]
const OID_organizationUnitName: OID = 53;
#[allow(non_upper_case_globals)]
const OID_title: OID = 54;
#[allow(non_upper_case_globals)]
const OID_description: OID = 55;
#[allow(non_upper_case_globals)]
const OID_name: OID = 56;
#[allow(non_upper_case_globals)]
const OID_givenName: OID = 57;
#[allow(non_upper_case_globals)]
const OID_initials: OID = 58;
#[allow(non_upper_case_globals)]
const OID_generationalQualifier: OID = 59;

/* Certificate extension IDs */
#[allow(non_upper_case_globals)]
const OID_subjectKeyIdentifier: OID = 60;
#[allow(non_upper_case_globals)]
const OID_keyUsage: OID = 61;
#[allow(non_upper_case_globals)]
const OID_subjectAltName: OID = 62;
#[allow(non_upper_case_globals)]
const OID_issuerAltName: OID = 63;
#[allow(non_upper_case_globals)]
const OID_basicConstraints: OID = 64;
#[allow(non_upper_case_globals)]
const OID_crlDistributionPoints: OID = 65;
#[allow(non_upper_case_globals)]
const OID_certPolicies: OID = 66;
#[allow(non_upper_case_globals)]
const OID_authorityKeyIdentifier: OID = 67;
#[allow(non_upper_case_globals)]
const OID_extKeyUsage: OID = 68;

/* Heimdal mechanisms */
#[allow(non_upper_case_globals)]
const OID_NetlogonMechanism: OID = 69;
#[allow(non_upper_case_globals)]
const OID_appleLocalKdcSupported: OID = 70;

/* EC-RDSA */
#[allow(non_upper_case_globals)]
const OID_gostCPSignA: OID = 71;
#[allow(non_upper_case_globals)]
const OID_gostCPSignB: OID = 72;
#[allow(non_upper_case_globals)]
const OID_gostCPSignC: OID = 73;
#[allow(non_upper_case_globals)]
const OID_gost2012PKey256: OID = 74;
#[allow(non_upper_case_globals)]
const OID_gost2012PKey512: OID = 75;
#[allow(non_upper_case_globals)]
const OID_gost2012Digest256: OID = 76;
#[allow(non_upper_case_globals)]
const OID_gost2012Digest512: OID = 77;
#[allow(non_upper_case_globals)]
const OID_gost2012Signature256: OID = 78;
#[allow(non_upper_case_globals)]
const OID_gost2012Signature512: OID = 79;
#[allow(non_upper_case_globals)]
const OID_gostTC26Sign256A: OID = 80;
#[allow(non_upper_case_globals)]
const OID_gostTC26Sign256B: OID = 81;
#[allow(non_upper_case_globals)]
const OID_gostTC26Sign256C: OID = 82;
#[allow(non_upper_case_globals)]
const OID_gostTC26Sign256D: OID = 83;
#[allow(non_upper_case_globals)]
const OID_gostTC26Sign512A: OID = 84;
#[allow(non_upper_case_globals)]
const OID_gostTC26Sign512B: OID = 85;
#[allow(non_upper_case_globals)]
const OID_gostTC26Sign512C: OID = 86;

/* OSCCA */
#[allow(non_upper_case_globals)]
const OID_sm2: OID = 87;
#[allow(non_upper_case_globals)]
const OID_sm3: OID = 88;
#[allow(non_upper_case_globals)]
const OID_SM2_with_SM3: OID = 89;
#[allow(non_upper_case_globals)]
const OID_sm3WithRSAEncryption: OID = 90;

/* TCG defined OIDS for TPM based keys */
#[allow(non_upper_case_globals)]
const OID_TPMLoadableKey: OID = 91;
#[allow(non_upper_case_globals)]
const OID_TPMImportableKey: OID = 92;
#[allow(non_upper_case_globals)]
const OID_TPMSealedData: OID = 93;

/* CSOR FIPS-202 SHA-3 */
#[allow(non_upper_case_globals)]
const OID_sha3_256: OID = 94;
#[allow(non_upper_case_globals)]
const OID_sha3_384: OID = 95;
#[allow(non_upper_case_globals)]
const OID_sha3_512: OID = 96;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha3_256: OID = 97;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha3_384: OID = 98;
#[allow(non_upper_case_globals)]
const OID_id_ecdsa_with_sha3_512: OID = 99;
#[allow(non_upper_case_globals)]
const OID_id_rsassa_pkcs1_v1_5_with_sha3_256: OID = 100;
#[allow(non_upper_case_globals)]
const OID_id_rsassa_pkcs1_v1_5_with_sha3_384: OID = 101;
#[allow(non_upper_case_globals)]
const OID_id_rsassa_pkcs1_v1_5_with_sha3_512: OID = 102;

/* NIST FIPS-204 ML-DSA */
#[allow(non_upper_case_globals)]
const OID_id_ml_dsa_44: OID = 103;
#[allow(non_upper_case_globals)]
const OID_id_ml_dsa_65: OID = 104;
#[allow(non_upper_case_globals)]
const OID_id_ml_dsa_87: OID = 105;

#[allow(non_upper_case_globals)]
const OID__NR: OID = 106;

const ASN1_OID: u8 = 0x06;

/* Linux errno values used by this file (architecture-independent). */
const EBADMSG: ffi::c_int = -74;
const ENOBUFS: ffi::c_int = -105;

#[repr(C)]
#[derive(Copy, Clone)]
struct OidSearchEntry {
    hash: u8,
    oid: OID,
}

/*
 * OID content-byte encodings (DER value bytes, without tag/length), in enum
 * order. This is the data equivalent of the generated oid_registry_data.c.
 */
static OID_ENCODINGS: [&[u8]; OID__NR as usize] = [
    /* OID_id_dsa_with_sha1: 1.2.840.10030.4.3 */
    &[0x2a, 0x86, 0x48, 0xce, 0x2e, 0x04, 0x03],
    /* OID_id_dsa: 1.2.840.10040.4.1 */
    &[0x2a, 0x86, 0x48, 0xce, 0x38, 0x04, 0x01],
    /* OID_id_ecPublicKey: 1.2.840.10045.2.1 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01],
    /* OID_id_prime192v1: 1.2.840.10045.3.1.1 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x01],
    /* OID_id_prime256v1: 1.2.840.10045.3.1.7 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07],
    /* OID_id_ecdsa_with_sha1: 1.2.840.10045.4.1 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x01],
    /* OID_id_ecdsa_with_sha224: 1.2.840.10045.4.3.1 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x01],
    /* OID_id_ecdsa_with_sha256: 1.2.840.10045.4.3.2 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02],
    /* OID_id_ecdsa_with_sha384: 1.2.840.10045.4.3.3 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x03],
    /* OID_id_ecdsa_with_sha512: 1.2.840.10045.4.3.4 */
    &[0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x04],
    /* OID_rsaEncryption: 1.2.840.113549.1.1.1 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01],
    /* OID_sha1WithRSAEncryption: 1.2.840.113549.1.1.5 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x05],
    /* OID_sha256WithRSAEncryption: 1.2.840.113549.1.1.11 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0b],
    /* OID_sha384WithRSAEncryption: 1.2.840.113549.1.1.12 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0c],
    /* OID_sha512WithRSAEncryption: 1.2.840.113549.1.1.13 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0d],
    /* OID_sha224WithRSAEncryption: 1.2.840.113549.1.1.14 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x0e],
    /* OID_data: 1.2.840.113549.1.7.1 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x01],
    /* OID_signed_data: 1.2.840.113549.1.7.2 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x07, 0x02],
    /* OID_email_address: 1.2.840.113549.1.9.1 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x01],
    /* OID_contentType: 1.2.840.113549.1.9.3 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x03],
    /* OID_messageDigest: 1.2.840.113549.1.9.4 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x04],
    /* OID_signingTime: 1.2.840.113549.1.9.5 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x05],
    /* OID_smimeCapabilites: 1.2.840.113549.1.9.15 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x0f],
    /* OID_smimeAuthenticatedAttrs: 1.2.840.113549.1.9.16.2.11 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x09, 0x10, 0x02, 0x0b],
    /* OID_mskrb5: 1.2.840.48018.1.2.2 */
    &[0x2a, 0x86, 0x48, 0x82, 0xf7, 0x12, 0x01, 0x02, 0x02],
    /* OID_krb5: 1.2.840.113554.1.2.2 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x01, 0x02, 0x02],
    /* OID_krb5u2u: 1.2.840.113554.1.2.2.3 */
    &[0x2a, 0x86, 0x48, 0x86, 0xf7, 0x12, 0x01, 0x02, 0x02, 0x03],
    /* OID_msIndirectData: 1.3.6.1.4.1.311.2.1.4 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x04],
    /* OID_msStatementType: 1.3.6.1.4.1.311.2.1.11 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x0b],
    /* OID_msSpOpusInfo: 1.3.6.1.4.1.311.2.1.12 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x0c],
    /* OID_msPeImageDataObjId: 1.3.6.1.4.1.311.2.1.15 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x0f],
    /* OID_msIndividualSPKeyPurpose: 1.3.6.1.4.1.311.2.1.21 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x01, 0x15],
    /* OID_msOutlookExpress: 1.3.6.1.4.1.311.16.4 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x10, 0x04],
    /* OID_ntlmssp: 1.3.6.1.4.1.311.2.2.10 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x02, 0x0a],
    /* OID_negoex: 1.3.6.1.4.1.311.2.2.30 */
    &[0x2b, 0x06, 0x01, 0x04, 0x01, 0x82, 0x37, 0x02, 0x02, 0x1e],
    /* OID_spnego: 1.3.6.1.5.5.2 */
    &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x02],
    /* OID_IAKerb: 1.3.6.1.5.2.5 */
    &[0x2b, 0x06, 0x01, 0x05, 0x02, 0x05],
    /* OID_PKU2U: 1.3.5.1.5.2.7 */
    &[0x2b, 0x05, 0x01, 0x05, 0x02, 0x07],
    /* OID_Scram: 1.3.6.1.5.5.14 */
    &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x0e],
    /* OID_certAuthInfoAccess: 1.3.6.1.5.5.7.1.1 */
    &[0x2b, 0x06, 0x01, 0x05, 0x05, 0x07, 0x01, 0x01],
    /* OID_sha1: 1.3.14.3.2.26 */
    &[0x2b, 0x0e, 0x03, 0x02, 0x1a],
    /* OID_id_ansip384r1: 1.3.132.0.34 */
    &[0x2b, 0x81, 0x04, 0x00, 0x22],
    /* OID_id_ansip521r1: 1.3.132.0.35 */
    &[0x2b, 0x81, 0x04, 0x00, 0x23],
    /* OID_sha256: 2.16.840.1.101.3.4.2.1 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01],
    /* OID_sha384: 2.16.840.1.101.3.4.2.2 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x02],
    /* OID_sha512: 2.16.840.1.101.3.4.2.3 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x03],
    /* OID_sha224: 2.16.840.1.101.3.4.2.4 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x04],
    /* OID_commonName: 2.5.4.3 */
    &[0x55, 0x04, 0x03],
    /* OID_surname: 2.5.4.4 */
    &[0x55, 0x04, 0x04],
    /* OID_countryName: 2.5.4.6 */
    &[0x55, 0x04, 0x06],
    /* OID_locality: 2.5.4.7 */
    &[0x55, 0x04, 0x07],
    /* OID_stateOrProvinceName: 2.5.4.8 */
    &[0x55, 0x04, 0x08],
    /* OID_organizationName: 2.5.4.10 */
    &[0x55, 0x04, 0x0a],
    /* OID_organizationUnitName: 2.5.4.11 */
    &[0x55, 0x04, 0x0b],
    /* OID_title: 2.5.4.12 */
    &[0x55, 0x04, 0x0c],
    /* OID_description: 2.5.4.13 */
    &[0x55, 0x04, 0x0d],
    /* OID_name: 2.5.4.41 */
    &[0x55, 0x04, 0x29],
    /* OID_givenName: 2.5.4.42 */
    &[0x55, 0x04, 0x2a],
    /* OID_initials: 2.5.4.43 */
    &[0x55, 0x04, 0x2b],
    /* OID_generationalQualifier: 2.5.4.44 */
    &[0x55, 0x04, 0x2c],
    /* OID_subjectKeyIdentifier: 2.5.29.14 */
    &[0x55, 0x1d, 0x0e],
    /* OID_keyUsage: 2.5.29.15 */
    &[0x55, 0x1d, 0x0f],
    /* OID_subjectAltName: 2.5.29.17 */
    &[0x55, 0x1d, 0x11],
    /* OID_issuerAltName: 2.5.29.18 */
    &[0x55, 0x1d, 0x12],
    /* OID_basicConstraints: 2.5.29.19 */
    &[0x55, 0x1d, 0x13],
    /* OID_crlDistributionPoints: 2.5.29.31 */
    &[0x55, 0x1d, 0x1f],
    /* OID_certPolicies: 2.5.29.32 */
    &[0x55, 0x1d, 0x20],
    /* OID_authorityKeyIdentifier: 2.5.29.35 */
    &[0x55, 0x1d, 0x23],
    /* OID_extKeyUsage: 2.5.29.37 */
    &[0x55, 0x1d, 0x25],
    /* OID_NetlogonMechanism: 1.2.752.43.14.2 */
    &[0x2a, 0x85, 0x70, 0x2b, 0x0e, 0x02],
    /* OID_appleLocalKdcSupported: 1.2.752.43.14.3 */
    &[0x2a, 0x85, 0x70, 0x2b, 0x0e, 0x03],
    /* OID_gostCPSignA: 1.2.643.2.2.35.1 */
    &[0x2a, 0x85, 0x03, 0x02, 0x02, 0x23, 0x01],
    /* OID_gostCPSignB: 1.2.643.2.2.35.2 */
    &[0x2a, 0x85, 0x03, 0x02, 0x02, 0x23, 0x02],
    /* OID_gostCPSignC: 1.2.643.2.2.35.3 */
    &[0x2a, 0x85, 0x03, 0x02, 0x02, 0x23, 0x03],
    /* OID_gost2012PKey256: 1.2.643.7.1.1.1.1 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x01, 0x01, 0x01],
    /* OID_gost2012PKey512: 1.2.643.7.1.1.1.2 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x01, 0x01, 0x02],
    /* OID_gost2012Digest256: 1.2.643.7.1.1.2.2 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x01, 0x02, 0x02],
    /* OID_gost2012Digest512: 1.2.643.7.1.1.2.3 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x01, 0x02, 0x03],
    /* OID_gost2012Signature256: 1.2.643.7.1.1.3.2 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x01, 0x03, 0x02],
    /* OID_gost2012Signature512: 1.2.643.7.1.1.3.3 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x01, 0x03, 0x03],
    /* OID_gostTC26Sign256A: 1.2.643.7.1.2.1.1.1 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x02, 0x01, 0x01, 0x01],
    /* OID_gostTC26Sign256B: 1.2.643.7.1.2.1.1.2 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x02, 0x01, 0x01, 0x02],
    /* OID_gostTC26Sign256C: 1.2.643.7.1.2.1.1.3 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x02, 0x01, 0x01, 0x03],
    /* OID_gostTC26Sign256D: 1.2.643.7.1.2.1.1.4 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x02, 0x01, 0x01, 0x04],
    /* OID_gostTC26Sign512A: 1.2.643.7.1.2.1.2.1 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x02, 0x01, 0x02, 0x01],
    /* OID_gostTC26Sign512B: 1.2.643.7.1.2.1.2.2 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x02, 0x01, 0x02, 0x02],
    /* OID_gostTC26Sign512C: 1.2.643.7.1.2.1.2.3 */
    &[0x2a, 0x85, 0x03, 0x07, 0x01, 0x02, 0x01, 0x02, 0x03],
    /* OID_sm2: 1.2.156.10197.1.301 */
    &[0x2a, 0x81, 0x1c, 0xcf, 0x55, 0x01, 0x82, 0x2d],
    /* OID_sm3: 1.2.156.10197.1.401 */
    &[0x2a, 0x81, 0x1c, 0xcf, 0x55, 0x01, 0x83, 0x11],
    /* OID_SM2_with_SM3: 1.2.156.10197.1.501 */
    &[0x2a, 0x81, 0x1c, 0xcf, 0x55, 0x01, 0x83, 0x75],
    /* OID_sm3WithRSAEncryption: 1.2.156.10197.1.504 */
    &[0x2a, 0x81, 0x1c, 0xcf, 0x55, 0x01, 0x83, 0x78],
    /* OID_TPMLoadableKey: 2.23.133.10.1.3 */
    &[0x67, 0x81, 0x05, 0x0a, 0x01, 0x03],
    /* OID_TPMImportableKey: 2.23.133.10.1.4 */
    &[0x67, 0x81, 0x05, 0x0a, 0x01, 0x04],
    /* OID_TPMSealedData: 2.23.133.10.1.5 */
    &[0x67, 0x81, 0x05, 0x0a, 0x01, 0x05],
    /* OID_sha3_256: 2.16.840.1.101.3.4.2.8 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x08],
    /* OID_sha3_384: 2.16.840.1.101.3.4.2.9 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x09],
    /* OID_sha3_512: 2.16.840.1.101.3.4.2.10 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x0a],
    /* OID_id_ecdsa_with_sha3_256: 2.16.840.1.101.3.4.3.10 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x0a],
    /* OID_id_ecdsa_with_sha3_384: 2.16.840.1.101.3.4.3.11 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x0b],
    /* OID_id_ecdsa_with_sha3_512: 2.16.840.1.101.3.4.3.12 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x0c],
    /* OID_id_rsassa_pkcs1_v1_5_with_sha3_256: 2.16.840.1.101.3.4.3.14 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x0e],
    /* OID_id_rsassa_pkcs1_v1_5_with_sha3_384: 2.16.840.1.101.3.4.3.15 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x0f],
    /* OID_id_rsassa_pkcs1_v1_5_with_sha3_512: 2.16.840.1.101.3.4.3.16 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x10],
    /* OID_id_ml_dsa_44: 2.16.840.1.101.3.4.3.17 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x11],
    /* OID_id_ml_dsa_65: 2.16.840.1.101.3.4.3.18 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x12],
    /* OID_id_ml_dsa_87: 2.16.840.1.101.3.4.3.19 */
    &[0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x03, 0x13],
];

const fn total_oid_data_len() -> usize {
    let mut sum: usize = 0;
    let mut i: usize = 0;
    while i < OID__NR as usize {
        sum += OID_ENCODINGS[i].len();
        i += 1;
    }
    sum
}

const OID_DATA_LEN: usize = total_oid_data_len();

const fn build_oid_index() -> [u16; (OID__NR as usize) + 1] {
    let mut out = [0u16; (OID__NR as usize) + 1];
    let mut i: usize = 0;
    let mut acc: u16 = 0;
    while i < OID__NR as usize {
        out[i] = acc;
        acc += OID_ENCODINGS[i].len() as u16;
        i += 1;
    }
    out[i] = acc;
    out
}

static OID_INDEX: [u16; (OID__NR as usize) + 1] = build_oid_index();

const fn build_oid_data() -> [u8; OID_DATA_LEN] {
    let mut out = [0u8; OID_DATA_LEN];
    let mut pos: usize = 0;
    let mut i: usize = 0;
    while i < OID__NR as usize {
        let enc = OID_ENCODINGS[i];
        let mut j: usize = 0;
        while j < enc.len() {
            out[pos] = enc[j];
            pos += 1;
            j += 1;
        }
        i += 1;
    }
    out
}

static OID_DATA: [u8; OID_DATA_LEN] = build_oid_data();

const fn oid_hash(data: &[u8]) -> u8 {
    let mut hash: u32 = (data.len() as u32).wrapping_sub(1);
    let mut i: usize = 0;
    while i < data.len() {
        hash = hash.wrapping_add((data[i] as u32).wrapping_mul(33));
        i += 1;
    }
    hash = (hash >> 24) ^ (hash >> 16) ^ (hash >> 8) ^ hash;
    (hash & 0xff) as u8
}

const fn oid_search_cmp(a: &OidSearchEntry, b: &OidSearchEntry) -> i32 {
    if (a.hash as u32) < (b.hash as u32) {
        return -1;
    }
    if (a.hash as u32) > (b.hash as u32) {
        return 1;
    }

    let a_len = OID_ENCODINGS[a.oid as usize].len();
    let b_len = OID_ENCODINGS[b.oid as usize].len();
    if a_len < b_len {
        return -1;
    }
    if a_len > b_len {
        return 1;
    }

    /* Variation is most likely to be at the tail end of the OID,
     * so do the comparison in reverse.
     */
    let mut k: usize = a_len;
    while k > 0 {
        k -= 1;
        let av = OID_ENCODINGS[a.oid as usize][k];
        let bv = OID_ENCODINGS[b.oid as usize][k];
        if av < bv {
            return -1;
        }
        if av > bv {
            return 1;
        }
    }
    0
}

const fn build_oid_search_table() -> [OidSearchEntry; OID__NR as usize] {
    let mut table = [OidSearchEntry { hash: 0u8, oid: 0 as OID }; OID__NR as usize];
    let mut i: usize = 0;
    while i < OID__NR as usize {
        table[i] = OidSearchEntry {
            hash: oid_hash(OID_ENCODINGS[i]),
            oid: i as OID,
        };
        i += 1;
    }

    /* Insertion sort: ascending hash, then size, then reverse value. */
    let mut i: usize = 1;
    while i < table.len() {
        let mut j: usize = i;
        while j > 0 {
            let cmp = oid_search_cmp(&table[j - 1], &table[j]);
            if cmp <= 0 {
                break;
            }
            let tmp = table[j - 1];
            table[j - 1] = table[j];
            table[j] = tmp;
            j -= 1;
        }
        i += 1;
    }

    table
}

static OID_SEARCH_TABLE: [OidSearchEntry; OID__NR as usize] = build_oid_search_table();

/// Find an OID registration for the specified data
///
/// `data`: Binary representation of the OID
/// `datasize`: Size of the binary representation
///
/// # Safety
///
/// `data` must be valid for reads of `datasize` bytes when `datasize > 0`.
#[no_mangle]
pub unsafe extern "C" fn look_up_OID(data: *const ffi::c_void, datasize: usize) -> OID {
    let octets = data as *const u8;

    /* Hash the OID data */
    let mut hash: u32 = datasize.wrapping_sub(1) as u32;
    let mut i: usize = 0;
    while i < datasize {
        let byte = unsafe { ptr::read_unaligned(octets.add(i)) } as u32;
        hash = hash.wrapping_add(byte.wrapping_mul(33));
        i += 1;
    }
    hash = (hash >> 24) ^ (hash >> 16) ^ (hash >> 8) ^ hash;
    hash &= 0xff;
    let hash = hash as u8;

    /* Binary search the OID registry.  OIDs are stored in ascending order
     * of hash value then ascending order of size and then in ascending
     * order of reverse value.
     */
    let mut i: usize = 0;
    let mut k: usize = OID__NR as usize;
    while i < k {
        let j: usize = (i + k) / 2;

        let xhash = OID_SEARCH_TABLE[j].hash;
        if xhash > hash {
            k = j;
            continue;
        }
        if xhash < hash {
            i = j + 1;
            continue;
        }

        let oid = OID_SEARCH_TABLE[j].oid;
        let oid_usize = oid as usize;
        let mut len: usize = (OID_INDEX[oid_usize + 1] - OID_INDEX[oid_usize]) as usize;
        if len > datasize {
            k = j;
            continue;
        }
        if len < datasize {
            i = j + 1;
            continue;
        }

        /* Variation is most likely to be at the tail end of the
         * OID, so do the comparison in reverse.
         */
        loop {
            if len == 0 {
                return oid;
            }
            len -= 1;
            let a = OID_DATA[(OID_INDEX[oid_usize] as usize) + len];
            let b = unsafe { ptr::read_unaligned(octets.add(len)) };
            if a > b {
                k = j;
                break;
            }
            if a < b {
                i = j + 1;
                break;
            }
        }
    }

    OID__NR
}
kernel::export_c_symbol_gpl!(look_up_OID);

/// Parse an OID from a bytestream
///
/// `data`: Binary representation of the header + OID
/// `datasize`: Size of the binary representation
/// `oid`: Pointer to oid to return result
///
/// Parse an OID from a bytestream that holds the OID in the format
/// ASN1_OID | length | oid. The length indicator must equal to datasize - 2.
/// -EBADMSG is returned if the bytestream is too short.
///
/// # Safety
///
/// `data` must be valid for reads of `datasize` bytes when `datasize > 0`.
/// `oid` must be a valid writable pointer to an `OID`.
#[no_mangle]
pub unsafe extern "C" fn parse_OID(
    data: *const ffi::c_void,
    datasize: usize,
    oid: *mut OID,
) -> ffi::c_int {
    let v = data as *const u8;

    /* we need 2 bytes of header and at least 1 byte for oid */
    if datasize < 3 {
        return EBADMSG;
    }

    let tag = unsafe { ptr::read_unaligned(v) };
    let len = unsafe { ptr::read_unaligned(v.add(1)) };
    if tag != ASN1_OID || (len as usize) != datasize - 2 {
        return EBADMSG;
    }

    let looked_up = unsafe { look_up_OID(v.add(2) as *const ffi::c_void, datasize - 2) };
    unsafe {
        ptr::write_unaligned(oid, looked_up);
    }
    0
}
kernel::export_c_symbol_gpl!(parse_OID);

fn fmt_u32(mut val: u32, out: &mut [u8; 12]) -> usize {
    if val == 0 {
        out[0] = b'0';
        return 1;
    }
    let mut tmp = [0u8; 12];
    let mut n: usize = 0;
    while val > 0 {
        tmp[n] = b'0' + (val % 10) as u8;
        val /= 10;
        n += 1;
    }
    let mut i: usize = 0;
    while i < n {
        out[i] = tmp[n - 1 - i];
        i += 1;
    }
    n
}

fn fmt_c_ulong(mut val: ffi::c_ulong, out: &mut [u8; 32]) -> usize {
    if val == 0 {
        out[0] = b'0';
        return 1;
    }
    let mut tmp = [0u8; 32];
    let mut n: usize = 0;
    while val > 0 {
        tmp[n] = b'0' + (val % 10) as u8;
        val /= 10;
        n += 1;
    }
    let mut i: usize = 0;
    while i < n {
        out[i] = tmp[n - 1 - i];
        i += 1;
    }
    n
}

/// Write bytes like snprintf: null-terminate if `bufsize > 0`, return the
/// number of bytes that would have been written (excluding null).
///
/// # Safety
///
/// `buf` must be valid for writes of `bufsize` bytes when `bufsize > 0`.
unsafe fn buf_write(buf: *mut u8, bufsize: usize, bytes: &[u8]) -> usize {
    let n = bytes.len();
    if bufsize > 0 {
        let copy = if n < bufsize { n } else { bufsize - 1 };
        let mut i: usize = 0;
        while i < copy {
            unsafe {
                ptr::write_unaligned(buf.add(i), bytes[i]);
            }
            i += 1;
        }
        unsafe {
            ptr::write_unaligned(buf.add(copy), 0u8);
        }
    }
    n
}

/// Print an Object Identifier into a buffer
///
/// `data`: The encoded OID to print
/// `datasize`: The size of the encoded OID
/// `buffer`: The buffer to render into
/// `bufsize`: The size of the buffer
///
/// The OID is rendered into the buffer in "a.b.c.d" format and the number of
/// bytes is returned.  -EBADMSG is returned if the data could not be interpreted
/// and -ENOBUFS if the buffer was too small.
///
/// # Safety
///
/// `data` must be valid for reads of `datasize` bytes when `datasize > 0`.
/// `buffer` must be valid for writes of `bufsize` bytes when `bufsize > 0`.
#[no_mangle]
pub unsafe extern "C" fn sprint_oid(
    data: *const ffi::c_void,
    datasize: usize,
    buffer: *mut ffi::c_char,
    bufsize: usize,
) -> ffi::c_int {
    let mut v = data as *const u8;
    let mut buf = buffer as *mut u8;
    let mut bufsize_mut: usize = bufsize;

    if datasize == 0 {
        // Avoid forming `null.add(0)`, which is UB under Rust's pointer rules
        // even though the C code only compares the resulting pointer.
        unsafe {
            let _ = buf_write(buf, bufsize_mut, b"(bad)");
        }
        return EBADMSG;
    }

    let end = unsafe { v.add(datasize) };

    if v >= end {
        unsafe {
            let _ = buf_write(buf, bufsize_mut, b"(bad)");
        }
        return EBADMSG;
    }

    let n_first = unsafe { ptr::read_unaligned(v) };
    v = unsafe { v.add(1) };

    let mut tmp = [0u8; 32];
    let mut pos: usize = 0;
    let mut nbuf = [0u8; 12];
    let a_len = fmt_u32((n_first / 40) as u32, &mut nbuf);
    let mut i: usize = 0;
    while i < a_len {
        tmp[pos] = nbuf[i];
        pos += 1;
        i += 1;
    }
    tmp[pos] = b'.';
    pos += 1;
    let b_len = fmt_u32((n_first % 40) as u32, &mut nbuf);
    i = 0;
    while i < b_len {
        tmp[pos] = nbuf[i];
        pos += 1;
        i += 1;
    }

    let count = unsafe { buf_write(buf, bufsize_mut, &tmp[..pos]) };
    let mut ret: ffi::c_int = count as ffi::c_int;
    if count >= bufsize_mut {
        return ENOBUFS;
    }
    buf = unsafe { buf.add(count) };
    bufsize_mut -= count;

    while v < end {
        let mut n = unsafe { ptr::read_unaligned(v) };
        v = unsafe { v.add(1) };

        let num: ffi::c_ulong;
        if (n & 0x80) == 0 {
            num = n as ffi::c_ulong;
        } else {
            let mut num_acc: ffi::c_ulong = (n & 0x7f) as ffi::c_ulong;
            loop {
                if v >= end {
                    unsafe {
                        let _ = buf_write(buf, bufsize_mut, b"(bad)");
                    }
                    return EBADMSG;
                }
                n = unsafe { ptr::read_unaligned(v) };
                v = unsafe { v.add(1) };
                num_acc <<= 7;
                num_acc |= (n & 0x7f) as ffi::c_ulong;
                if (n & 0x80) == 0 {
                    break;
                }
            }
            num = num_acc;
        }

        let mut tmp2 = [0u8; 32];
        tmp2[0] = b'.';
        let mut nbuf2 = [0u8; 32];
        let n_len = fmt_c_ulong(num, &mut nbuf2);
        let mut j: usize = 0;
        while j < n_len {
            tmp2[1 + j] = nbuf2[j];
            j += 1;
        }
        let count2 = unsafe { buf_write(buf, bufsize_mut, &tmp2[..(1 + n_len)]) };
        ret += count2 as ffi::c_int;
        if count2 >= bufsize_mut {
            return ENOBUFS;
        }
        buf = unsafe { buf.add(count2) };
        bufsize_mut -= count2;
    }

    ret
}
kernel::export_c_symbol_gpl!(sprint_oid);

#[kunit_tests(rust_oid_registry)]
mod tests {
    use super::*;
    use core::ffi;

    #[test]
    fn test_sha256_round_trip() {
        // SHA-256 OID: 2.16.840.1.101.3.4.2.1
        // DER encoding: 06 09 60 86 48 01 65 03 04 02 01
        let der: [u8; 11] = [0x06, 0x09, 0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
        let content: [u8; 9] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];

        // look_up_OID hit
        let oid = unsafe {
            super::look_up_OID(content.as_ptr() as *const ffi::c_void, content.len())
        };
        assert_eq!(oid, OID_sha256);

        // parse_OID
        let mut parsed: OID = OID__NR;
        let ret = unsafe {
            super::parse_OID(
                der.as_ptr() as *const ffi::c_void,
                der.len(),
                &mut parsed as *mut OID,
            )
        };
        assert_eq!(ret, 0);
        assert_eq!(parsed, OID_sha256);

        // sprint_oid
        let mut buf = [0u8; 64];
        let ret = unsafe {
            super::sprint_oid(
                content.as_ptr() as *const ffi::c_void,
                content.len(),
                buf.as_mut_ptr() as *mut ffi::c_char,
                buf.len(),
            )
        };
        assert!(ret > 0);
        let expected = b"2.16.840.1.101.3.4.2.1";
        let got = &buf[..(ret as usize)];
        assert_eq!(got, expected);
    }

    #[test]
    fn test_parse_oid_malformed_or_truncated() {
        let mut oid: OID = OID__NR;

        // Truncated: too short
        let short: [u8; 2] = [0x06, 0x01];
        let ret = unsafe {
            super::parse_OID(
                short.as_ptr() as *const ffi::c_void,
                short.len(),
                &mut oid as *mut OID,
            )
        };
        assert_eq!(ret, -74); // -EBADMSG

        // Wrong tag
        let bad_tag: [u8; 3] = [0x05, 0x01, 0x00];
        let ret = unsafe {
            super::parse_OID(
                bad_tag.as_ptr() as *const ffi::c_void,
                bad_tag.len(),
                &mut oid as *mut OID,
            )
        };
        assert_eq!(ret, -74);

        // Length mismatch
        let bad_len: [u8; 3] = [0x06, 0x02, 0x2a];
        let ret = unsafe {
            super::parse_OID(
                bad_len.as_ptr() as *const ffi::c_void,
                bad_len.len(),
                &mut oid as *mut OID,
            )
        };
        assert_eq!(ret, -74);
    }

    #[test]
    fn test_lookup_oid_hit_and_miss() {
        // Hit: SHA-256 content bytes
        let sha256: [u8; 9] = [0x60, 0x86, 0x48, 0x01, 0x65, 0x03, 0x04, 0x02, 0x01];
        let oid = unsafe {
            super::look_up_OID(sha256.as_ptr() as *const ffi::c_void, sha256.len())
        };
        assert_eq!(oid, OID_sha256);

        // Miss: unknown OID content (1.2.3.4)
        let unknown: [u8; 3] = [0x2a, 0x03, 0x04];
        let oid = unsafe {
            super::look_up_OID(unknown.as_ptr() as *const ffi::c_void, unknown.len())
        };
        assert_eq!(oid, OID__NR);
    }
}
