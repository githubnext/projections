import assert from 'node:assert/strict'
import test from 'node:test'
import {filesOnly, forbiddenDependency, forbiddenSource} from './check-extractor-isolation.mjs'

test('descriptors must be statically identifiable', () => {
  const descriptor = 'trust: Trust::None,\naccess: projections_extractor_sdk::Access::Files,'
  assert.equal(filesOnly(descriptor), true)
  assert.equal(filesOnly(descriptor.replace('Access::Files', 'Access::Checkout')), false)
  assert.throws(() => filesOnly(descriptor.replace('Trust::None', 'trust()')))
})

test('network and process dependencies and Tokio features are rejected', () => {
  for (const name of ['reqwest', 'ureq', 'hyper', 'isahc', 'curl', 'attohttpc', 'duct']) {
    assert.equal(forbiddenDependency(name, ''), true)
  }
  assert.equal(forbiddenDependency('tokio', 'default,net,rt'), true)
  assert.equal(forbiddenDependency('tokio', 'process'), true)
  assert.equal(forbiddenDependency('tokio', 'default,net (*)'), true)
  assert.equal(forbiddenDependency('tokio', 'default,rt'), false)
})

test('Rust source cannot use network or process APIs', () => {
  assert.equal(forbiddenSource('use std::net::TcpStream;'), true)
  assert.equal(forbiddenSource('use std::{fs, process::Command};'), true)
  assert.equal(forbiddenSource('use std::{io::{self, Read}, net::TcpStream};'), true)
  assert.equal(forbiddenSource('use std::{fs::{self, File}, process::Command};'), true)
  assert.equal(forbiddenSource('use std::process::*;'), true)
  assert.equal(forbiddenSource('use std::process::{self, ExitCode};'), true)
  assert.equal(forbiddenSource('use {std::{io::{self, Read}, net::TcpStream}};'), true)
  assert.equal(forbiddenSource('use {std::process as child};'), true)
  assert.equal(forbiddenSource('use {std::process::*};'), true)
  assert.equal(forbiddenSource('use std::*;'), true)
  assert.equal(forbiddenSource('use std::{io, *};'), true)
  assert.equal(forbiddenSource('use std::{self as s};'), true)
  assert.equal(forbiddenSource('use std::process as child; child::Command::new("x");'), true)
  assert.equal(forbiddenSource('use std::{fs, process}; process::Command::new("x");'), true)
  assert.equal(forbiddenSource('use std as s; s::net::TcpStream::connect("x");'), true)
  assert.equal(forbiddenSource('use std::process::ExitCode;'), false)
  assert.equal(forbiddenSource('let s = "std::net"; // std::process'), false)
  assert.equal(forbiddenSource('#[cfg(test)]\nmod tests {\nuse std::net::TcpListener;\n}'), false)
})
