module a_rebel_plunder;

//wait for army to be in idle state, returns pointer to army
//in case the army is obsolete -> return 0
CArmy *wait_for_completion(long hArmy)
{
  CArmy   *pArmy;
  long    lStatus;
  do {
    this->Sleep(2000);
    
    //Getting the army
    if (pArmy = HMO(hArmy)) {
      if (!EngageRandomArmyAround(pArmy, 14))
        ShowThoughts(pArmy, FALSE);
      lStatus = pArmy->GetStatusID();
    }
    
  }while(pArmy && lStatus != AS_IDLE && lStatus != AS_CAMPING);
  return pArmy;
};


//aware sleep -> in case if rebel leader needs help -> cancel sleep!
CArmy *SleepAlertable(long hArmy, long lTime, long lSleepSlice)
{
  //Army pointer
  CArmy   *pArmy;
  
  //temp
  long    lT;
  long    hTarget;
  
  //Getting the army
  pArmy = HMO(hArmy); 
  if (!pArmy) 
    return 0;
   
  //Extended sleep    
  do {
    if (GoalExpired(pArmy))
      break;
    
    if (lTime < lSleepSlice) 
      lT = lTime;
    else       
      lT = lSleepSlice;
      
    this->Sleep(lT);
    lTime -= lT;
    
    //Getting the army
    pArmy = HMO(hArmy); 
    if (!pArmy) 
      return 0;
      
    //Do we need to help the rebel leader?
    if (HelpLeader(pArmy)) {
      pArmy = wait_for_completion(hArmy);
      return pArmy;
    }
    else {
      ShowThoughts(pArmy, FALSE);
    }
    
  }while(lTime);
  
  return pArmy;
};



void main(long hArmy)
{
  TrackRebelScripts(1);
  do {
  
    CArmy       *pArmy;
    long        hTarget;
    long        lAction;

    //Sleep a while
    pArmy = SleepAlertable(hArmy, GetRangedRnd(5000, 20000), 1000);  
    if (!pArmy || !IsRebel(pArmy)) 
      break;
    
    //Update rebel goal
    if (UpdateGoal(pArmy)) 
      break;
      
    //Try to migrate?      
    if (Migrate(pArmy)){
      pArmy = wait_for_completion(hArmy);
      if (!pArmy) 
        break;
    }
      
    //Select next target
    hTarget = SelectNextTarget(pArmy, &lAction);
    if (lAction == AC_CAMP || lAction == AC_FORTIFY) {
      SleepAlertable(hArmy, hTarget, 10000);
    }
    else if (hTarget) {
    
      //Start action
      pArmy->ExecuteAction(lAction, hTarget);
      
      pArmy = wait_for_completion(hArmy);
      if (!pArmy) 
        break;
        
      //in case rebel has just quit (for example killed the king or climed independance)
      if (!IsRebel(pArmy))
        break;
    }
  }while (777);
  
  TrackRebelScripts(-1);
  return 0;
};