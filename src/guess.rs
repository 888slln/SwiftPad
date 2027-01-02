//! Guesses the language of text that has no file name to go by, such as code that was
//! just put in a new tab. It looks for lines that are typical of a language, and would
//! rather say nothing than be wrong.
use super::lang::{self, Lang};

/// Only the start of the text counts.
pub const MOST: usize = 16 * 1024;
/// How much a language needs, and by how much it has to win.
const ENOUGH: i32 = 6;
const AHEAD: i32 = 3;

/// A typical line: `^` is its start, `$` its end, and `*` is anything in between. The
/// number is how much that says about the language.
type Sign = (&'static str, i32);
struct Kind {
    name: &'static str,
    /// It has everything that this language has, and some more.
    over: &'static str,
    /// Capitals don't matter.
    any: bool,
    signs: &'static [Sign],
}
const fn kind(name: &'static str, over: &'static str, any: bool, signs: &'static [Sign]) -> Kind {
    Kind {
        name,
        over,
        any,
        signs,
    }
}
#[rustfmt::skip]
const KINDS: &[Kind] = &[
    kind("C", "", false, &[
        ("^#include <*.h>$", 6), ("^#include \"*\"$", 6), ("^#include <*>", 4), ("^#ifndef ", 3), ("^#ifdef ", 3), ("^#define ", 4),
        ("^#pragma ", 3), ("^#endif", 2), ("^int main(", 5), ("^void *(*)$", 2), ("^void *(*) {$", 2), ("^static *(*)", 1), ("^typedef struct", 5),
        ("^struct * {$", 2), ("printf(\"*\\n\"", 3), ("malloc(", 3), ("sizeof(", 3), ("unsigned int ", 2), ("unsigned char ", 2),
        ("const char *", 1), ("size_t ", 2), ("^return 0;$", 2), ("->", 1), ("NULL", 1), ("^for (int *;*;*)", 1),
    ]),
    kind("C++", "C", false, &[
        ("^#include <iostream>", 6), ("^#include <string>", 5), ("^#include <vector>", 5), ("^#include <map>", 5), ("^#include <algorithm>", 5),
        ("^#include <memory>", 5), ("std::", 5), ("^using namespace *;$", 5), ("^namespace * {$", 2), ("^namespace *$", 1), ("^template <", 5), ("^template<", 5),
        ("cout <<", 5), ("cin >>", 5), ("^public:$", 5), ("^private:$", 5), ("^protected:$", 5), ("^class * : public ", 6), ("nullptr", 4),
        ("^virtual ", 3), (" override;", 2), ("constexpr ", 4), ("static_cast<", 5), ("reinterpret_cast<", 5), ("dynamic_cast<", 5),
        ("^*::*(*) {$", 2), ("^void setup() {$", 6), ("^void loop() {$", 6), ("unique_ptr<", 4), ("^delete *;$", 2), ("^class * {$", 1), ("noexcept", 3),
    ]),
    kind("C#", "", false, &[
        ("^using System;", 7), ("^using System.*;$", 7), ("^using *.*;$", 2), ("^namespace *$", 2), ("^namespace *;$", 2), ("Console.WriteLine(", 7), ("Console.ReadLine(", 6),
        ("{ get; set; }", 7), ("{ get; }", 5), ("{ get; private set; }", 7), ("static void Main(", 6), ("^public class *", 2), ("^internal ", 4),
        ("^public partial class ", 6), ("^public async Task", 6), ("^[*]$", 1), ("^private readonly ", 4), ("^foreach (var * in ", 6), ("^public override ", 4),
        ("string.IsNullOrEmpty(", 6), ("^var * = new ", 3), ("^#region", 5), ("^/// <summary>", 4), ("^public static ", 1), ("nameof(", 3), ("^public string *", 2),
    ]),
    kind("Java", "", false, &[
        ("^import java.", 7), ("^import javax.", 7), ("^import static *;$", 5), ("^import org.*;$", 4), ("^import com.*;$", 4), ("^package *;$", 5), ("System.out.print", 7),
        ("public static void main(String", 8), ("^public class *", 2), ("^public interface *", 2), ("^@Override$", 5), ("^private final ", 4), ("^public final ", 3),
        (" extends * {$", 2), (" implements *{$", 4), (" throws *{$", 4), ("^private static final ", 5), ("^public static final ", 5), ("new ArrayList<", 5),
        ("new HashMap<", 5), ("^@*$", 1), ("^private String ", 4), ("^public String ", 4), ("^String * = ", 3), ("^final ", 2), ("^public static ", 1), (".equals(", 2),
    ]),
    kind("JavaScript", "", false, &[
        ("console.log(", 5), ("console.error(", 5), ("^const * = require(", 7), ("^var * = require(", 7), ("^module.exports", 7), ("^exports.", 4), ("^import * from '*'", 6), ("^import * from \"*\"", 6),
        ("^} from '*'", 5), ("^} from \"*\"", 5), ("^export default ", 6), ("^export const ", 5), ("^export function ", 5), ("^export class ", 4), ("^const * = ", 2), ("^let * = *;$", 2), ("^function *(*) {$", 4), ("^async function ", 5),
        ("function(*) {$", 4), ("function (*) {$", 4), (" => {$", 4), ("=> *;$", 1), ("document.", 4), ("window.", 3), ("===", 3), ("!==", 3),
        ("addEventListener(", 5), ("JSON.stringify(", 4), ("JSON.parse(", 4), (" await fetch(", 5), ("^'use strict'", 7), ("^\"use strict\"", 7), ("^$('", 6), ("^$(\"", 4), ("^$(document", 7), ("^$(function", 7), ("^var * = *;$", 2), ("typeof ", 2), ("^});$", 2), ("new Promise(", 5),
    ]),
    kind("TypeScript", "JavaScript", false, &[
        ("^interface * {$", 4), ("^export interface ", 7), ("^export type ", 7), ("^type * = ", 4), ("^import type ", 7), ("^export enum ", 6), ("^enum * {$", 2), (": string;$", 4), (": number;$", 4), (": boolean;$", 4),
        (": string,", 3), (": string)", 4), (": number)", 4), (": number,", 3), ("): void ", 5), ("): Promise<", 6), ("): string ", 5), ("): number ", 5), (" as const", 4), ("^private *: ", 4), ("^public *: ", 3),
        ("^readonly *: ", 5), ("^const *: * = ", 4), ("^let *: * = ", 4), ("^declare ", 4), ("^export declare ", 8), ("^export abstract class", 5), (": any", 3),
    ]),
    kind("Python", "", false, &[
        ("^def *(*):$", 6), ("^def *(*) -> *:$", 7), ("^async def *:$", 7), ("^class *:$", 4), ("^class *(*):$", 5), ("^from * import ", 5), ("^import numpy", 7), ("^import pandas", 7), ("^import os$", 6), ("^import sys$", 6),
        ("^import re$", 6), ("^import *$", 1), ("^import * as *$", 3), ("^if __name__ == ", 9), ("^if *:$", 2), ("^elif *:$", 4), ("^else:$", 3), ("^for * in *:$", 5), ("^while *:$", 2), ("^try:$", 5), ("^except *:$", 5),
        ("^except:$", 5), ("^finally:$", 3), ("^with * as *:$", 6), ("self.", 3), ("^print(*)$", 3), ("^print(f\"", 5), ("^@*$", 1), ("^\"\"\"", 3), ("^raise *(*)$", 4), ("lambda *:", 3), (" is not None", 4), (" is None", 3),
        ("^pass$", 4), ("len(", 1), ("range(", 2),
    ]),
    kind("PowerShell", "", true, &[
        ("^param(", 4), ("^param (", 4), ("^[cmdletbinding(", 8), ("^function *-* {$", 6), ("^function *-*{$", 6), ("^function *-*$", 4), ("write-host ", 7), ("write-output ", 7), ("write-error ", 6), ("get-childitem", 7), ("get-content ", 7), ("set-content ", 6),
        ("new-object ", 6), ("foreach-object", 7), ("where-object", 7), ("select-object", 6), ("get-process", 5), ("get-service", 5), ("set-location", 5), ("import-module ", 6), ("invoke-webrequest", 6), ("test-path ", 5), ("join-path ", 5), ("start-process ", 5),
        ("remove-item ", 6), ("copy-item ", 6), ("new-item ", 6), ("^$* = ", 2), (" -eq ", 2), (" -ne ", 2), (" -match ", 2), ("$_.", 4), ("$env:", 4), ("$true", 2), ("$null", 2), ("$psscriptroot", 7), ("^$erroractionpreference", 8), (" -erroraction ", 5),
        ("^if ($* -", 4), ("^if($* -", 4), ("^foreach ($* in $", 6), ("^foreach($* in $", 6), ("[system.", 3), ("[string]$", 5), ("[switch]$", 6), ("[int]$", 4), ("^<#", 4), ("-foregroundcolor ", 5), ("^get-", 2), ("^set-", 1), ("^@{$", 3), ("^moduleversion = ", 8), ("^functionstoexport = ", 8), ("^#requires ", 8),
    ]),
    kind("Batch", "", true, &[
        ("^@echo off", 9), ("^rem ", 3), ("^:: ", 2), ("^echo.$", 4), ("^echo *", 1), ("^set *=", 2), ("^set /p ", 7), ("^set /a ", 7), ("^setlocal", 6), ("^endlocal", 6), ("^goto ", 4), ("^goto :", 6), ("^:*$", 1), ("^pause$", 4),
        ("%~dp0", 7), ("%~1", 4), ("%errorlevel%", 6), ("^if errorlevel ", 6), ("^if not errorlevel ", 6), ("^if exist ", 5), ("^if not exist ", 5), ("^if \"%", 5), ("^for %%", 7), ("^for /f ", 7), ("^for /", 5), ("^call :", 6), ("^call ", 2), ("^exit /b", 7), ("^cls$", 5), ("^title ", 1),
        (" >nul", 3), ("^cd /d ", 6), ("%*%\\", 2), ("^start \"\" ", 5), ("^taskkill ", 4), ("^xcopy ", 4), ("^reg add ", 4), ("^del /", 4), ("^chcp ", 5),
    ]),
    kind("Shell", "", false, &[
        ("^set -e", 7), ("^if [ * ]; then$", 8), ("^if [[ * ]]; then$", 8), ("; then$", 5), ("^then$", 4), ("^fi$", 6), ("^done$", 4), ("; do$", 5), ("^esac$", 7), ("^case * in$", 5), (";;$", 4), ("^elif [", 5), ("^export *=\"", 6), ("^export PATH=", 7), ("^echo \"*$", 2), ("^echo ", 1), ("^sudo ", 5),
        ("^apt-get ", 5), ("^for * in *; do", 7), ("^while *; do", 6), ("^source ", 2), ("^local *=", 3), ("^*() {$", 3), ("$(", 1), ("${", 1), ("\"$1\"", 4), ("\"$@\"", 6), (" | grep ", 4), (" | awk ", 4), (" | sed ", 4), (" > /dev/null", 5), ("2>&1", 2), ("^chmod ", 4), ("^mkdir -p ", 4), ("^cd \"", 2), ("^exit 1$", 3), ("^exit 0$", 3), ("^fi ", 2),
        ("^curl ", 3), ("^git clone ", 4), ("^npm install", 3), ("^pip install ", 3),
    ]),
    kind("SQL", "", true, &[
        ("^select * from ", 8), ("^select *,$", 2), ("^select$", 4), ("^select *$", 1), ("^from *$", 1), ("^where * = ", 3), ("^where *", 1), ("^insert into ", 8), ("^values (", 5), ("^values$", 4), ("^update * set ", 8), ("^delete from ", 7), ("^create table ", 9), ("^create index ", 8), ("^create unique index ", 9), ("^create view ", 8),
        ("^create or replace ", 7), ("^create procedure ", 8), ("^create function ", 7), ("^alter table ", 9), ("^drop table ", 9), ("^create database ", 8), ("^use *;$", 2), ("^left join ", 7), ("^inner join ", 7), ("^join * on ", 7), ("^group by ", 6), ("^order by ", 6), (" primary key", 5), (" not null", 3), ("varchar(", 5),
        ("^begin transaction", 6), ("^commit;$", 4), ("^declare @", 6), ("^go$", 3), (" int,$", 3), ("^union all$", 6), ("^having ", 2), ("^limit *;$", 4), ("^grant * on ", 6), ("^with * as ($", 5), ("^on *.* = *.*", 4),
    ]),
    kind("CSS", "", false, &[
        ("^.* {$", 3), ("^.*{$", 2), ("^#* {$", 3), ("^body {$", 4), ("^body{$", 4), ("^html {$", 4), ("^:root {$", 8), ("^* {$", 1), ("^@media ", 7), ("^@import url(", 7), ("^@keyframes ", 7), ("^@font-face ", 7), ("^@charset ", 7), ("^color: *;$", 5), ("^background: *;$", 5), ("^background-color: *;$", 6), ("^margin: *;$", 6),
        ("^padding: *;$", 6), ("^display: *;$", 6), ("^font-size: *;$", 6), ("^font-family: *;$", 6), ("^font-weight: *;$", 6), ("^width: *;$", 4), ("^height: *;$", 4), ("^border: *;$", 5), ("^position: *;$", 4), ("^--*: *;$", 5), ("^text-align: *;$", 6), ("^border-radius: *;$", 6), ("^.*{*:*;*}$", 6), ("^*{*:*px*}$", 4),
    ]),
    kind("Go", "", false, &[
        ("^package main$", 8), ("^package *$", 3), ("^import ($", 7), ("^import \"*\"$", 4), ("^func main() {$", 7), ("^func *(*) *{$", 4), ("^func (* *) *(", 7), (" := ", 3), ("^if err != nil {$", 8), ("fmt.Print", 7), ("fmt.Sprintf(", 6), ("fmt.Errorf(", 6), ("^type * struct {$", 7), ("^type * interface {$", 7), ("^defer ", 3), ("^go func(", 7), ("^for * := range ", 7), ("make([]", 6), ("make(map[", 6), ("make(chan ", 6), ("^return nil, ", 4), ("^\"*\"$", 1), ("[]string", 3), ("[]byte", 4), ("^var * *$", 1),
    ]),
    kind("Rust", "", false, &[
        ("^fn main() {$", 7), ("^fn *(*) {$", 4), ("^fn *(*) -> * {$", 6), ("^pub fn ", 7), ("^pub struct ", 7), ("^pub enum ", 7), ("^pub mod ", 7), ("^mod *;$", 3), ("^use std::", 8), ("^use crate::", 8), ("^use super::", 8), ("^use *::*;$", 6), ("^let mut ", 6), ("^let * = *;$", 1), ("println!(", 7), ("^#[derive(", 8), ("^#![", 7), ("^#[", 4), ("^impl * for * {$", 7), ("^impl * {$", 6), ("^impl<", 7), ("^match * {$", 5), (".unwrap()", 5), ("&mut ", 3), ("&str", 4), ("Vec<", 3), ("Option<", 3), ("Result<", 2), (" => {$", 1), ("Some(", 3), ("format!(", 5), ("vec![", 5), ("&self", 4), ("^///", 1),
    ]),
    kind("Kotlin", "", false, &[
        ("^fun main(", 8), ("^fun *(*) {$", 6), ("^fun *(*): * {$", 7), ("^fun *(*) = ", 7), ("^override fun ", 8), ("^private fun ", 8), ("^suspend fun ", 8), ("^data class ", 8), ("^val * = ", 4), ("^private val ", 6), ("^println(", 3), ("^package *.*$", 3), ("^import *.*$", 1), ("^import kotlin", 8), ("^import android", 4), ("^object * {$", 4), ("^companion object", 8), ("^when (*) {$", 6), ("^sealed class ", 7), ("^class *(*val *", 6), (": String", 2), (": Int", 2), ("listOf(", 4), ("mutableListOf(", 6), ("?.let {", 6), (" -> ", 1),
    ]),
    kind("Swift", "", false, &[
        ("^import Foundation$", 8), ("^import UIKit$", 8), ("^import SwiftUI$", 8), ("^func *(*) {$", 2), ("^func *(*) -> * {$", 6), ("^guard let ", 8), ("^if let * = *{$", 3), ("^var *: * {$", 5), ("^var *: * = ", 2), ("^let *: * = ", 2), ("^let * = *$", 1), ("^struct *: * {$", 5), ("^extension * {$", 6), ("^class *: * {$", 3), ("^protocol * {$", 6), ("^@State ", 7), ("^@IBOutlet ", 8), ("^@main$", 5), ("some View", 7), ("^print(\"*\\(*", 6), ("^print(", 1), ("^override func ", 8), ("^private func ", 7), ("^case .*:$", 3), (": String", 1), (": Int", 1), ("^init(*) {$", 5), ("self.", 1),
    ]),
    kind("PHP", "", false, &[
        ("^<?php", 12), ("<?= ", 8), ("^$* = *;$", 2), ("^echo *;$", 4), ("$this->", 7), ("^$*->*;$", 3), ("^function *($*", 5), ("^public function ", 7), ("^private function ", 7), ("^protected function ", 7), ("^use *\\*;$", 7), ("^namespace *\\*;$", 7), ("^foreach ($* as $", 8), ("$_GET[", 8), ("$_POST[", 8), ("$_SERVER[", 8), ("isset($", 7), (" => '", 1), ("array(", 2), ("^require_once ", 6), ("^if (*$*) {$", 1), ("new \\*", 2),
    ]),
    kind("Ruby", "", false, &[
        ("^require '*'$", 6), ("^require \"*\"$", 5), ("^require_relative ", 8), ("^def *$", 2), ("^end$", 2), ("^puts ", 5), ("^attr_accessor ", 9), ("^attr_reader ", 9), (" do |*|$", 7), ("^module *$", 2), ("^class * < *$", 6), ("^class *$", 1), ("^elsif ", 3), ("^unless ", 3), ("^gem '", 7), ("^gem \"", 7), ("^source '", 3), (".each do ", 6), ("^include *$", 1), ("@* = ", 2), ("^private$", 3), (".nil?", 5), (".new(", 1), ("#{", 2), ("^rescue", 4), ("^begin$", 1), (" => :", 2), ("^it '*' do$", 7), ("^describe ", 3),
    ]),
    kind("Lua", "", false, &[
        ("^local function ", 9), ("^local * = require", 9), ("^local * = ", 5), ("^local *$", 1), ("^function *(*)$", 3), ("^end$", 2), ("^end)$", 4), ("^if * then$", 3), ("^elseif * then$", 4), ("^for * in pairs(", 9), ("^for * in ipairs(", 9), ("^for * do$", 3), ("^-- ", 1), ("^--[[", 6), (" ~= ", 4), ("^print(*)$", 2), ("^return *$", 1), (" .. ", 2), ("nil", 1), ("^repeat$", 3), ("^until ", 3),
    ]),
    kind("Perl", "", false, &[
        ("^use strict;$", 9), ("^use warnings;$", 9), ("^use *::*;$", 4), ("^my $", 7), ("^my @", 7), ("^my %", 7), ("^my (", 6), ("^sub * {$", 6), ("^print \"*\";$", 3), (" =~ ", 5), ("@_", 4), ("^package *;$", 1), ("^foreach my ", 8), ("^our ", 3), ("^elsif (", 4), ("$_", 1), ("->{", 5), ("^1;$", 6), (" qw(", 7), ("^unless (", 4), ("^chomp", 6), (" or die ", 6), ("shift;$", 4), ("^=head", 5), ("^=cut$", 6), ("^=over", 5), ("^=item", 4), ("^=back$", 5), ("^package *::*;$", 6), ("$self->", 6), ("$self", 2), ("^our $", 5), ("^use *;$", 1), ("^return $*;$", 1),
    ]),
    kind("R", "", false, &[
        ("^library(", 9), (" <- function(", 9), ("^* <- *", 3), ("%>%", 6), ("ggplot(", 7), ("^data.frame(", 6), ("data.frame(", 5), ("read.csv(", 7), (" <- c(", 6), ("^install.packages(", 8), ("^summary(", 3), ("^plot(", 3), ("na.rm = ", 6), ("TRUE", 1),
    ]),
    kind("Visual Basic", "", true, &[
        ("^dim * as ", 9), ("^public sub ", 8), ("^private sub ", 8), ("^sub *()$", 6), ("^end sub$", 7), ("^end function$", 7), ("^end if$", 3), ("^public function *(*", 3), ("^option explicit", 9), ("^imports *", 5), ("^dim *$", 3), ("^set * = ", 3), ("msgbox ", 6), ("msgbox(", 5), ("^next$", 3), ("^wscript.", 8), ("^end class$", 6), ("^end module$", 8), (" byval ", 5), ("^if * then$", 1), ("^elseif * then$", 1), ("^loop$", 2), ("^' ", 1), ("createobject(", 6), ("^for * = * to *$", 4), ("^private const ", 2), ("^for each * in ", 4), ("^attribute vb_", 9),
    ]),
    kind("Pascal", "", true, &[
        ("^program *;$", 8), ("^unit *;$", 8), ("^interface$", 5), ("^implementation$", 7), ("^uses *", 3), ("^uses$", 6), ("^begin$", 2), ("^end;$", 4), ("^end.$", 9), (" := ", 2), ("writeln(", 7), ("readln", 6), ("^procedure ", 5), ("^function *: *;$", 7), ("^var$", 4), ("^type$", 3), (": integer;$", 6), (": string;$", 2), ("^if * then$", 1), ("^for * := * to * do$", 9), ("= class(", 6), ("^{$", 2),
    ]),
    kind("CMake", "", true, &[
        ("^cmake_minimum_required(", 12), ("^project(", 5), ("^add_executable(", 9), ("^add_library(", 9), ("^target_link_libraries(", 9), ("^target_include_directories(", 9), ("^find_package(", 9), ("^set(", 4), ("^add_subdirectory(", 9), ("^endif()", 6), ("^if(", 1), ("^message(status ", 7), ("^include(", 2), ("^install(", 3), ("^function(", 3), ("^endfunction()", 8), ("^macro(", 4), ("^endmacro()", 8), ("^foreach(* ", 2), ("^endforeach()", 8), ("^list(append ", 9), ("^string(replace ", 7), ("^string(regex ", 8),
        ("^find_library(", 9), ("^find_path(", 9), ("^find_program(", 9), ("^set_property(", 9), ("^set_target_properties(", 9), ("^option(", 4), ("^else()", 5), ("^cmake_policy(", 9), ("^target_compile_", 9),
    ]),
    kind("Makefile", "", false, &[
        ("^.PHONY:", 12), ("^all: ", 4), ("^all:$", 6), ("^clean:$", 7), ("$(CC)", 7), ("$(CXX)", 7), ("$(CFLAGS)", 7), ("^CFLAGS", 6), ("^CC = ", 6), ("^CC := ", 7), ("^CC=", 5), ("$(MAKE)", 7), ("$@", 2), ("$<", 4), ("$^", 4), ("^ifeq (", 6), ("^ifdef ", 2), ("^endif$", 1), ("^%.o: ", 9), ("^*: *.o", 4), ("^* := $(", 5), ("^install: ", 4), ("^install:$", 4), ("^include ", 1), ("$(", 1),
    ]),
];

/// A part of a pattern has to be a whole word where it starts or ends with a letter.
fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
fn place(line: &[u8], part: &[u8], from: usize, any: bool) -> Option<usize> {
    let (first, last) = (*part.first()?, *part.last()?);
    let same = |a: &[u8]| {
        if any {
            a.eq_ignore_ascii_case(part)
        } else {
            a == part
        }
    };
    let end = line.len().checked_sub(part.len())?;
    (from..=end).find(|&i| {
        let after = line.get(i + part.len());
        (any || line[i] == first)
            && same(&line[i..i + part.len()])
            && !(word(first) && i > 0 && word(line[i - 1]))
            && !(word(last) && after.is_some_and(|b| word(*b)) && part.len() < 4)
    })
}
fn matches(line: &[u8], sign: &str, any: bool) -> bool {
    let start = sign.strip_prefix('^');
    let sign = start.unwrap_or(sign);
    let end = sign.strip_suffix('$').filter(|s| !s.is_empty());
    let sign = end.unwrap_or(sign);
    let mut at = 0;
    let mut parts = sign.split('*').peekable();
    let mut first = true;
    while let Some(part) = parts.next() {
        let part = part.as_bytes();
        let last = parts.peek().is_none();
        if part.is_empty() {
            first = false;
            // Something has to be there.
            if last && at >= line.len() {
                return false;
            }
            continue;
        }
        // Between two parts there is at least one character.
        let from = if first { 0 } else { at + 1 };
        let here = if first && start.is_some() {
            &line[..line.len().min(part.len() + 1)]
        } else {
            line
        };
        let Some(i) = place(here, part, from, any) else {
            return false;
        };
        if first && start.is_some() && i != 0 {
            return false;
        }
        at = i + part.len();
        if last && end.is_some() && at != line.len() {
            if !line
                .len()
                .checked_sub(part.len())
                .is_some_and(|i| i >= from && i >= at && place(line, part, i, any) == Some(i))
            {
                return false;
            }
        }
        first = false;
    }
    true
}
fn points(kind: &Kind, lines: &[&[u8]]) -> i32 {
    let mut sum = 0;
    for (sign, worth) in kind.signs {
        // Seeing the same again says less.
        let n = lines
            .iter()
            .filter(|l| matches(l, sign, kind.any))
            .take(3)
            .count() as i32;
        if n > 0 {
            sum += worth + worth * (n - 1) / 2;
        }
    }
    sum
}
/// The program in a first line such as `#!/usr/bin/env python3`.
fn program(line: &str) -> Option<&'static str> {
    let mut words = line.strip_prefix("#!")?.split_whitespace();
    let mut name = words.next()?.rsplit('/').next()?;
    if name == "env" {
        name = words.find(|w| !w.starts_with('-') && !w.contains('='))?;
    }
    let name = name.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
    Some(match name {
        "sh" | "bash" | "zsh" | "ksh" | "dash" | "ash" => "Shell",
        "python" | "pypy" => "Python",
        "perl" => "Perl",
        "ruby" => "Ruby",
        "node" | "nodejs" | "bun" => "JavaScript",
        "deno" | "ts-node" | "tsx" => "TypeScript",
        "php" => "PHP",
        "lua" | "luajit" => "Lua",
        "Rscript" => "R",
        "pwsh" | "powershell" => "PowerShell",
        "make" => "Makefile",
        _ => return None,
    })
}
/// JSON, as far as it goes: `{"name":` or a list of such things, quotes or numbers.
fn json(text: &str) -> bool {
    let b = text.as_bytes();
    let skip = |mut i: usize| {
        while b.get(i).is_some_and(u8::is_ascii_whitespace) {
            i += 1
        }
        i
    };
    let quoted = |i: usize| {
        let mut i = i + 1;
        while let Some(&c) = b.get(i) {
            match c {
                b'\\' => i += 2,
                b'"' => return Some(i + 1),
                b'\n' => return None,
                _ => i += 1,
            }
        }
        None
    };
    let mut i = 0;
    let mut list = false;
    while b.get(i) == Some(&b'[') {
        list = true;
        i = skip(i + 1);
    }
    match b.get(i) {
        Some(b'{') => {
            let i = skip(i + 1);
            b.get(i) == Some(&b'"') && quoted(i).is_some_and(|i| b.get(skip(i)) == Some(&b':'))
        }
        // A list with only values has to be a list from start to end.
        Some(b'"' | b'-' | b'0'..=b'9') if list => {
            let odd = |c: char| c.is_alphabetic() || "{}()=;<>".contains(c);
            let plain: String = text.split('"').step_by(2).collect();
            text.ends_with(']') && text.contains(',') && !plain.contains(odd)
        }
        _ => false,
    }
}
/// What is after `name =`.
fn setting(l: &str) -> Option<&str> {
    let (k, v) = l.split_once('=')?;
    let k = k.trim();
    let fine = |c: char| c.is_alphanumeric() || " ._-/\\".contains(c);
    (!k.is_empty() && k.chars().all(fine)).then(|| v.trim())
}
/// Settings in sections. TOML has quotes around its text.
fn settings(lines: &[&str]) -> Option<&'static str> {
    let note = |l: &&&str| !l.starts_with(['#', ';']);
    let rows: Vec<&&str> = lines.iter().filter(note).collect();
    let head = |l: &str| {
        let name = l.strip_prefix('[').and_then(|l| l.strip_suffix(']'));
        name.is_some_and(|n| {
            !n.is_empty() && !n.contains(['(', '"', ',', '=', '$']) && !n.starts_with(' ')
        })
    };
    let heads = rows.iter().filter(|l| head(l)).count();
    let values: Vec<&str> = rows.iter().filter_map(|l| setting(l)).collect();
    if heads == 0 || values.is_empty() || !(head(rows[0]) || setting(rows[0]).is_some()) {
        return None;
    }
    // Long values in TOML go on in the next lines.
    let quoted = |v: &&&str| v.starts_with(['"', '[', '{', '\'']);
    let strict = values.iter().filter(quoted).count();
    if strict * 2 >= values.len() {
        return Some("TOML");
    }
    (rows.len() - heads - values.len() <= rows.len() / 10).then_some("INI")
}
/// `name: value` in most lines, with at least one list or group.
fn yaml(text: &str) -> bool {
    let mut lines = text.lines().filter(|l| {
        let l = l.trim_start();
        !l.is_empty() && !l.starts_with('#')
    });
    let (mut all, mut keys, mut groups, mut deep, mut pairs) = (0, 0, 0, 0, 0);
    // Lists for people start with a capital and have no steps in them.
    let low = |l: &str| l.starts_with(|c: char| c.is_ascii_lowercase());
    let strict = text.lines().any(|l| l.starts_with("  ")) || low(text);
    let first = lines.next().unwrap_or("");
    let mut within = None;
    let marked = first.trim_end() == "---";
    let first = (!marked).then_some(first);
    for line in first.into_iter().chain(lines) {
        let l = line.trim_start().trim_end();
        // What follows `run: |` is other text.
        if marked && l == "---" {
            // The head of a Markdown file.
            return false;
        }
        let here = line.len() - line.trim_start().len();
        if within.is_some_and(|w| here > w) {
            continue;
        }
        all += 1;
        let ends = [": |", ": >", ": |-", ": >-", ": |+"];
        within = ends.iter().any(|e| l.ends_with(e)).then_some(here);
        let l = match l.strip_prefix("- ") {
            Some(l) => {
                deep += 1;
                l
            }
            None => l,
        };
        deep += line.starts_with(' ') as i32;
        let key = |k: &str| {
            let fine = |c: char| c.is_ascii_alphanumeric() || "_-./$\"'".contains(c);
            !k.is_empty() && k.chars().all(fine)
        };
        if l.ends_with([';', '{', ',', '(']) {
            return false;
        }
        if l.strip_suffix(':').is_some_and(key) {
            keys += 1;
            groups += 1;
        } else if l.split_once(": ").is_some_and(|(k, _)| key(k)) {
            keys += 1;
            pairs += 1;
        } else if line.trim_start().starts_with("- ") {
            keys += 1;
        }
    }
    keys >= 2 && keys * 10 >= all * 7 && (marked || groups > 0 && deep > 0 && pairs > 0 && strict)
}
fn markup(text: &str) -> Option<&'static str> {
    let head = text.get(..text.len().min(400)).unwrap_or(text);
    let low = head.to_ascii_lowercase();
    if low.starts_with("<?php") {
        return Some("PHP");
    }
    if low.starts_with("<?xml") {
        return Some("XML");
    }
    if low.starts_with("<!doctype html") || low.starts_with("<html") {
        return Some("HTML");
    }
    let rest = low.strip_prefix("<!--").and_then(|r| r.split_once("-->"));
    let rest = rest.map_or(low.as_str(), |r| r.1.trim_start());
    let name: String = rest
        .strip_prefix('<')?
        .chars()
        .take_while(|c| c.is_alphanumeric() || "-:_.".contains(*c))
        .collect();
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) || name.contains("://") {
        return None;
    }
    // Something in it has to end, or this is only a word in angle brackets.
    if !text.contains("</") && !text.contains("/>") {
        return None;
    }
    let page = "a article aside body button div footer form h1 h2 h3 head header img input label li \
         link main meta nav ol p script section span style table template tr ul br hr select td strong em b i code pre \
         blockquote dd dt dl th tbody thead title font center";
    Some(if page.split(' ').any(|t| t == name) {
        "HTML"
    } else {
        "XML"
    })
}
fn diff(lines: &[&str]) -> bool {
    lines.iter().any(|l| l.starts_with("diff --git "))
        || lines.windows(3).any(|w| {
            w[0].starts_with("--- ") && w[1].starts_with("+++ ") && w[2].starts_with("@@ -")
        })
}
/// Writing with pieces of code in it, such as a readme. That stays plain, because the
/// formatted view of Markdown would be a surprise while typing.
fn document(text: &str) -> bool {
    let count = |f: fn(&str) -> bool| text.lines().filter(|l| f(l)).count();
    let links = count(|l| l.contains("](http") || l.contains("](/") || l.contains("](#"));
    count(|l| l.starts_with("```") || l.starts_with("[![")) > 0 || links > 1
}
/// The language of this text, or None to leave it plain. `text` may be cut off.
pub fn guess(text: &str) -> Option<&'static str> {
    let text = text.trim_start_matches('\u{feff}').trim();
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if let Some(name) = program(lines.first()?) {
        return Some(name);
    }
    if let Some(name) = markup(text) {
        return Some(name);
    }
    if json(text) {
        return Some("JSON");
    }
    if diff(&lines) {
        return Some("Diff");
    }
    if document(text) {
        return None;
    }
    if let Some(name) = settings(&lines) {
        return Some(name);
    }
    if yaml(text) {
        return Some("YAML");
    }
    let raw: Vec<&[u8]> = lines.iter().map(|l| l.as_bytes()).collect();
    let own: Vec<i32> = KINDS.iter().map(|k| points(k, &raw)).collect();
    let base = |k: &Kind| KINDS.iter().position(|b| b.name == k.over);
    let sums: Vec<i32> = (0..KINDS.len())
        .map(|i| {
            own[i]
                + base(&KINDS[i])
                    .filter(|_| own[i] >= 5)
                    .map_or(0, |b| own[b])
        })
        .collect();
    // The first of equals, so C stays C.
    let best = (0..sums.len()).rev().max_by_key(|&i| sums[i])?;
    let near =
        |i: &usize| *i != best && base(&KINDS[best]) != Some(*i) && base(&KINDS[*i]) != Some(best);
    let next = (0..sums.len()).filter(near).map(|i| sums[i]).max()?;
    if sums[best] >= ENOUGH && sums[best] >= next + AHEAD.max(next / 4) {
        // One sign in a long text is an example in it.
        let long = lines.len() as i32 / 8;
        return (sums[best] >= long).then_some(KINDS[best].name);
    }
    None
}
pub fn language(text: &[u8]) -> Option<&'static Lang> {
    let text = match std::str::from_utf8(text) {
        Ok(t) => t,
        // The end may be in the middle of a letter.
        Err(e) if e.error_len().is_none() => std::str::from_utf8(&text[..e.valid_up_to()]).ok()?,
        Err(_) => return None,
    };
    guess(text).and_then(lang::named)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn knows_short_pieces_of_code() {
        for (want, text) in [
            ("C++", "#include <iostream>\n\nint main() {\n    std::cout << \"Hello\" << std::endl;\n    return 0;\n}"),
            ("C++", "#include <iostream>\nusing namespace std;\nint main()\n{\n\tcout << \"hi\";\n}"),
            ("C++", "void setup() {\n  pinMode(13, OUTPUT);\n}\n\nvoid loop() {\n  digitalWrite(13, HIGH);\n}"),
            ("C", "#include <stdio.h>\n\nint main(void) {\n    printf(\"Hello\\n\");\n    return 0;\n}"),
            ("C#", "using System;\n\nclass Program\n{\n    static void Main()\n    {\n        Console.WriteLine(\"Hi\");\n    }\n}"),
            ("Java", "public class Main {\n    public static void main(String[] args) {\n        System.out.println(\"Hi\");\n    }\n}"),
            ("JavaScript", "const name = 'Ann';\nfunction greet(who) {\n  console.log(`Hi ${who}`);\n}\ngreet(name);"),
            ("JavaScript", "document.querySelector('#go').addEventListener('click', () => {\n  alert('hi');\n});"),
            ("TypeScript", "interface User {\n  name: string;\n  age: number;\n}\nconst u: User = { name: 'Ann', age: 3 };"),
            ("Python", "def add(a, b):\n    return a + b\n\nprint(add(1, 2))"),
            ("Python", "import os\n\nfor f in os.listdir('.'):\n    print(f)"),
            ("PowerShell", "Get-ChildItem -Recurse | Where-Object { $_.Length -gt 1MB }"),
            ("PowerShell", "$files = Get-ChildItem C:\\Temp\nforeach ($f in $files) {\n    Write-Host $f.Name\n}"),
            ("Batch", "@echo off\nset NAME=World\necho Hello %NAME%\npause"),
            ("Shell", "#!/usr/bin/env bash\necho hi"),
            ("Shell", "for f in *.txt; do\n  echo \"$f\"\ndone"),
            ("SQL", "SELECT id, name FROM users WHERE age > 30 ORDER BY name;"),
            ("SQL", "select u.id,\n       u.name\nfrom users u\ninner join orders o on o.user_id = u.id\nwhere o.total > 10"),
            ("SQL", "CREATE TABLE users (\n  id INT PRIMARY KEY,\n  name VARCHAR(50) NOT NULL\n);"),
            ("HTML", "<div class=\"a\">\n  <p>Hi</p>\n</div>"),
            ("HTML", "<!DOCTYPE html>\n<html><body>Hi</body></html>"),
            ("XML", "<?xml version=\"1.0\"?>\n<note><to>Ann</to></note>"),
            ("XML", "<settings><size>3</size></settings>"),
            ("CSS", "body {\n  color: #333;\n  margin: 0;\n}"),
            ("CSS", ".button:hover {\n  background-color: red;\n}"),
            ("JSON", "{\n  \"name\": \"Ann\",\n  \"age\": 3\n}"),
            ("JSON", "[{\"id\": 1}, {\"id\": 2}]"),
            ("JSON", "[1, 2, \"three\"]"),
            ("YAML", "services:\n  web:\n    image: nginx\n    ports:\n      - \"80:80\""),
            ("INI", "[window]\nwidth=800\nheight=600"),
            ("TOML", "[package]\nname = \"app\"\nversion = \"0.1.0\""),
            ("Go", "package main\n\nimport \"fmt\"\n\nfunc main() {\n\tfmt.Println(\"Hi\")\n}"),
            ("Rust", "fn main() {\n    let mut n = 1;\n    n += 1;\n    println!(\"{n}\");\n}"),
            ("Kotlin", "fun main() {\n    val name = \"Ann\"\n    println(\"Hi $name\")\n}"),
            ("Swift", "import SwiftUI\n\nstruct A: View {\n    var body: some View {\n        Text(\"Hi\")\n    }\n}"),
            ("PHP", "<?php\necho 'Hi';"),
            ("PHP", "$user = $_POST['user'];\nif (isset($user)) {\n    echo $user;\n}"),
            ("Ruby", "class Dog\n  attr_reader :name\n  def initialize(name)\n    @name = name\n  end\nend"),
            ("Lua", "local x = 5\nfor i, v in ipairs(t) do\n  print(v)\nend"),
            ("Perl", "use strict;\nuse warnings;\nmy $x = 1;\nprint \"$x\\n\";"),
            ("R", "x <- c(1, 2, 3)\nmean(x)"),
            ("Visual Basic", "Sub Hello()\n    Dim s As String\n    MsgBox s\nEnd Sub"),
            ("Pascal", "program Hi;\nbegin\n  writeln('Hi');\nend."),
            ("CMake", "cmake_minimum_required(VERSION 3.20)\nproject(a)\nadd_executable(a a.cpp)"),
            ("Makefile", "all: app\n\napp: main.o\n\t$(CC) -o $@ $^\n\nclean:\n\trm -f *.o"),
            ("Diff", "--- a/x\n+++ b/x\n@@ -1 +1 @@\n-a\n+b"),
        ] {
            assert_eq!(guess(text), Some(want), "{text}");
            // Line ends and room around it make no difference.
            let text = format!("\r\n\r\n{}\r\n  ", text.replace('\n', "\r\n"));
            assert_eq!(guess(&text), Some(want), "{text}");
        }
    }
    #[test]
    fn leaves_ordinary_text_alone() {
        for text in [
            "",
            "   \n\n",
            "hello",
            "Dear Ann,\n\nThank you for your letter. I hope that you are well.\n\nBest wishes,\nBen",
            "Shopping:\n- milk\n- eggs\n- bread",
            "Meeting notes\n\nDate: Monday\nWho: Ann, Ben\n\n- talk about the budget\n- pick a date for the move",
            "Trip\n\nWho: Ann\nBring:\n- a tent\n- food",
            "TODO\n[ ] call the bank\n[x] pay rent\n[ ] book flights",
            "Import the photos from the camera, then select the best ones from the folder.",
            "Please update the list and set the price to 20.\nLet me know if it works for you.",
            "name,age,city\nAnn,31,Paris\nBen,28,Rome",
            "https://example.com/a?b=1&c=2\nhttps://example.com/d",
            "192.168.0.1\n192.168.0.2",
            "1. Open the door\n2. Go in; then wait\n3. Close it (slowly)",
            "user: ann\npassword hint: the usual one",
            "<3 this song",
            "<ann@example.com>",
            "[draft] Ideas for the trip\n\nGo by train, maybe.",
            "{not json}",
            "2027-01-02 10:15:03 INFO started\n2027-01-02 10:15:04 WARN low memory",
            "C:\\Users\\Ann\\Documents\\a.txt",
            "# Title\n\nText with `code` in it.\n\n```js\nconst a = require('a');\nconsole.log(a);\n```",
            "---\ntitle: A page\ntags: one\n---\n\nSome text here.",
        ] {
            assert_eq!(guess(text), None, "{text}");
        }
    }
    #[test]
    fn takes_any_text() {
        let mut dice = crate::scan::Dice(3);
        let parts = [
            "<", ">", "/", "\"", "[", "]", "{", "}", ":", "=", "\n", "\\", "#!", "---", "é", "漢",
            "- ", "a", " ", "$", "*", "(", ")", "```",
        ];
        for _ in 0..3000 {
            let n = dice.roll(40);
            let text: String = (0..n).map(|_| parts[dice.roll(parts.len())]).collect();
            guess(&text);
            let bytes = text.as_bytes();
            language(&bytes[..dice.roll(bytes.len() + 1)]);
        }
    }
    /// Shows the guess for each file in a list.
    #[test]
    #[ignore = "needs a list of files in GUESS"]
    fn many() {
        let list = std::fs::read_to_string(std::env::var("GUESS").unwrap()).unwrap();
        let start = std::time::Instant::now();
        for f in list.lines() {
            let text = std::fs::read(f).unwrap();
            let name = language(&text[..text.len().min(MOST)]).map_or("-", |l| l.name);
            println!("GUESS\t{name}\t{f}");
        }
        println!("TIME {:?} for {}", start.elapsed(), list.lines().count());
    }
}
