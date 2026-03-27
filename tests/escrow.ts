import * as anchor from "@coral-xyz/anchor";
import { Program, BN } from "@coral-xyz/anchor";
import { Escrow } from "../target/types/escrow";
import {
    createMint,
    createAssociatedTokenAccount,
    mintTo,
    getAccount,
    TOKEN_PROGRAM_ID,
} from "@solana/spl-token";
import { assert } from "chai";
import * as fs from "fs";

describe("escrow", () => {
    const provider = anchor.AnchorProvider.env();
    anchor.setProvider(provider);
    const program = anchor.workspace.Escrow as Program<Escrow>;
    const connection = provider.connection;

    let maker: anchor.web3.Keypair;
    let taker: anchor.web3.Keypair;
    let mintA: anchor.web3.PublicKey;
    let mintB: anchor.web3.PublicKey;
    let makerAtaA: anchor.web3.PublicKey;
    let makerAtaB: anchor.web3.PublicKey;
    let takerAtaA: anchor.web3.PublicKey;
    let takerAtaB: anchor.web3.PublicKey;
    let escrowPda: anchor.web3.PublicKey;
    let vault: anchor.web3.PublicKey;

    const seed = new BN(Math.floor(Math.random() * 1000000));
    const takeSeed = new BN(Math.floor(Math.random() * 1000000));
    const refundSeed = new BN(Math.floor(Math.random() * 1000000));
    const receive = new BN(500_000);
    const amount = new BN(1_000_000);
    const expiry = new BN(Math.floor(Date.now() / 1000) + 86400);

    function deriveEscrow(makerPubkey: anchor.web3.PublicKey, s: BN) {
        const [pda] = anchor.web3.PublicKey.findProgramAddressSync(
            [
                Buffer.from("escrow"),
                makerPubkey.toBuffer(),
                s.toArrayLike(Buffer, "le", 8),
            ],
            program.programId
        );
        return pda;
    }

    function deriveVault(
        escrow: anchor.web3.PublicKey,
        mint: anchor.web3.PublicKey
    ) {
        return anchor.utils.token.associatedAddress({ mint, owner: escrow });
    }

    before(async () => {
        maker = anchor.web3.Keypair.fromSecretKey(
            Buffer.from(
                JSON.parse(
                    fs.readFileSync(
                        process.env.ANCHOR_WALLET ||
                        `${process.env.HOME}/.config/solana/id.json`,
                        "utf-8"
                    )
                )
            )
        );

        taker = anchor.web3.Keypair.generate();
        const transferTx = new anchor.web3.Transaction().add(
            anchor.web3.SystemProgram.transfer({
                fromPubkey: maker.publicKey,
                toPubkey: taker.publicKey,
                lamports: 2 * anchor.web3.LAMPORTS_PER_SOL,
            })
        );
        await provider.sendAndConfirm(transferTx, [maker]);

        mintA = await createMint(connection, maker, maker.publicKey, null, 6);
        mintB = await createMint(connection, taker, taker.publicKey, null, 6);

        makerAtaA = await createAssociatedTokenAccount(
            connection, maker, mintA, maker.publicKey
        );
        makerAtaB = await createAssociatedTokenAccount(
            connection, maker, mintB, maker.publicKey
        );
        takerAtaA = await createAssociatedTokenAccount(
            connection, taker, mintA, taker.publicKey
        );
        takerAtaB = await createAssociatedTokenAccount(
            connection, taker, mintB, taker.publicKey
        );

        await mintTo(connection, maker, mintA, makerAtaA, maker, 10_000_000);
        await mintTo(connection, taker, mintB, takerAtaB, taker, 10_000_000);

        escrowPda = deriveEscrow(maker.publicKey, seed);
        vault = deriveVault(escrowPda, mintA);

        console.log("maker:", maker.publicKey.toString());
        console.log("taker:", taker.publicKey.toString());
        console.log("mintA:", mintA.toString());
        console.log("mintB:", mintB.toString());
        console.log("escrowPda:", escrowPda.toString());
        console.log("vault:", vault.toString());
    });

    // ── make ──────────────────────────────────────────────
    it("make — creates escrow and deposits Token A", async () => {
        await program.methods
            .make(seed, receive, amount, expiry)
            .accountsPartial({
                maker: maker.publicKey,
                escrow: escrowPda,
                mintA,
                mintB,
                makerAtaA,
                vault,
                tokenProgram: TOKEN_PROGRAM_ID,
            })
            .signers([maker])
            .rpc();

        const escrow = await program.account.escrow.fetch(escrowPda);
        assert.equal(escrow.maker.toString(), maker.publicKey.toString());
        assert.equal(escrow.mintA.toString(), mintA.toString());
        assert.equal(escrow.mintB.toString(), mintB.toString());
        assert.equal(escrow.receive.toString(), receive.toString());

        const vaultAccount = await getAccount(connection, vault);
        assert.equal(vaultAccount.amount.toString(), amount.toString());
        console.log("✅ make passed");
    });

    // ── update ────────────────────────────────────────────
    it("update — changes receive amount", async () => {
        const newReceive = new BN(750_000);

        await program.methods
            .update(newReceive)
            .accountsPartial({
                maker: maker.publicKey,
                escrow: escrowPda,
            })
            .signers([maker])
            .rpc();

        const escrow = await program.account.escrow.fetch(escrowPda);
        assert.equal(escrow.receive.toString(), newReceive.toString());

        // reset back to original for take test
        await program.methods
            .update(receive)
            .accountsPartial({
                maker: maker.publicKey,
                escrow: escrowPda,      // ← fixed
            })
            .signers([maker])
            .rpc();

        console.log("✅ update passed");
    });

    // ── take ──────────────────────────────────────────────
    it("take — completes the swap", async () => {
        const takeSeed = new BN(Math.floor(Math.random() * 1000000));
        const takeEscrow = deriveEscrow(maker.publicKey, takeSeed);
        const takeVault = deriveVault(takeEscrow, mintA);

        await program.methods
            .make(takeSeed, receive, amount, expiry)
            .accountsPartial({
                maker: maker.publicKey,
                escrow: takeEscrow,
                mintA,
                mintB,
                makerAtaA,
                vault: takeVault,
                tokenProgram: TOKEN_PROGRAM_ID,
            })
            .signers([maker])
            .rpc();

        const makerAtaBBefore = await getAccount(connection, makerAtaB);

        await program.methods
            .take()
            .accountsPartial({
                taker: taker.publicKey,
                escrow: takeEscrow,
                mintA,
                mintB,
                vault: takeVault,
                takerAtaA,
                takerAtaB,
                makerAtaB,
                tokenProgram: TOKEN_PROGRAM_ID, // ← fixed
            })
            .signers([taker])
            .rpc();

        const makerAtaBAfter = await getAccount(connection, makerAtaB);
        assert.equal(
            (makerAtaBAfter.amount - makerAtaBBefore.amount).toString(),
            receive.toString()
        );
        console.log("✅ take passed");
    });

    // ── refund ────────────────────────────────────────────
    it("refund — returns Token A to maker", async () => {
        const takeSeed = new BN(Math.floor(Math.random() * 1000000));
        const refundEscrow = deriveEscrow(maker.publicKey, refundSeed);
        const refundVault = deriveVault(refundEscrow, mintA);

        await program.methods
            .make(refundSeed, receive, amount, expiry)
            .accountsPartial({
                maker: maker.publicKey,
                escrow: refundEscrow,
                mintA,
                mintB,
                makerAtaA,
                vault: refundVault,
                tokenProgram: TOKEN_PROGRAM_ID,
            })
            .signers([maker])
            .rpc();

        const makerAtaABefore = await getAccount(connection, makerAtaA);

        await program.methods
            .refund()
            .accountsPartial({
                maker: maker.publicKey,
                escrow: refundEscrow,
                mintA,
                vault: refundVault,
                makerAtaA,
                tokenProgram: TOKEN_PROGRAM_ID, // ← fixed
            })
            .signers([maker])
            .rpc();

        const makerAtaAAfter = await getAccount(connection, makerAtaA);
        assert.equal(
            (makerAtaAAfter.amount - makerAtaABefore.amount).toString(),
            amount.toString()
        );
        console.log("✅ refund passed");
    });
});