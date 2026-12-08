package com.example.data.local

import android.content.Context
import androidx.room.Database
import androidx.room.Room
import androidx.room.RoomDatabase

@Database(
    entities = [
        LocalPassportEntity::class,
        OutboxEventEntity::class,
        GpsCheckpointEntity::class,
        RevocationEntryEntity::class
    ],
    version = 1,
    exportSchema = false
)
abstract class MineraProofDatabase : RoomDatabase() {
    abstract fun dao(): MineraProofDao

    companion object {
        @Volatile
        private var instance: MineraProofDatabase? = null

        fun getInstance(context: Context): MineraProofDatabase {
            return instance ?: synchronized(this) {
                instance ?: Room.databaseBuilder(
                    context.applicationContext,
                    MineraProofDatabase::class.java,
                    "mineraproof_vault.db"
                ).fallbackToDestructiveMigration(dropAllTables = true)
                    .build()
                    .also { instance = it }
            }
        }
    }
}
